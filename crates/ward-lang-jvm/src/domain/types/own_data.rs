//! Which methods of a source class only hand out what is theirs to give: every value they return
//! is the object itself, a field of the class or an object they made, with `new` or a static
//! factory, directly, through a local that holds nothing else or through another method of the
//! class that does the same. A caller of such a method reaches no stranger.
use super::model::JvmClass;
use super::syntax::{child, name_of, text};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;

const EXPRESSION: &str = "expression";
const DEFERRED: [&str; 2] = ["lambdaExpression", "classBody"];

/// A method of a class as the source writes it.
pub(super) struct Body<'a> {
    pub name: String,
    pub parameters: usize,
    pub block: &'a SyntaxNode,
}

/// What the names in a class can stand for.
struct Names<'a> {
    fields: HashSet<&'a str>,
    /// The class and the classes around it, by simple name.
    around: HashSet<&'a str>,
    /// Whether the dotted name is a type.
    is_type: &'a dyn Fn(&str) -> bool,
}

/// What the names in one body can stand for.
struct Scope<'a> {
    names: &'a Names<'a>,
    /// The methods of the class known to hand out own data, by name and parameter count.
    methods: &'a HashSet<(String, usize)>,
    locals: HashSet<String>,
}

/// Marks the methods of `class` whose bodies hand out only own data; `is_type` tells whether a
/// dotted name is a type.
pub(super) fn mark(class: &mut JvmClass, bodies: &[Body<'_>], is_type: &dyn Fn(&str) -> bool) {
    let names = Names {
        fields: class.fields.iter().map(|field| field.name.as_str()).collect(),
        around: class.name.rsplit('.').next().unwrap_or_default().split('$').collect(),
        is_type,
    };
    let mut found: HashSet<(String, usize)> = HashSet::new();
    loop {
        let before = found.len();
        // Overloads of one parameter count are not told apart at a call, so all must qualify.
        let qualifying: Vec<bool> = bodies.iter().map(|body| hands_out(body.block, &names, &found)).collect();
        for body in bodies {
            let all = bodies.iter().zip(&qualifying).filter(|(other, _)| other.name == body.name && other.parameters == body.parameters).all(|(_, good)| *good);
            if all {
                found.insert((body.name.clone(), body.parameters));
            }
        }
        if found.len() == before {
            break;
        }
    }
    for method in &mut class.methods {
        method.hands_out_own = found.contains(&(method.name.clone(), method.params.len()));
    }
}

/// Whether the block returns something, and nothing but own data and `null`.
fn hands_out(block: &SyntaxNode, names: &Names<'_>, methods: &HashSet<(String, usize)>) -> bool {
    let mut returned = Vec::new();
    let mut locals = Vec::new();
    collect(block, &mut returned, &mut locals);
    let scope = Scope { names, methods, locals: locals.iter().map(|(name, _)| name.clone()).collect() };
    let own = own_locals(&locals, &scope);
    let values: Vec<&SyntaxNode> = returned.into_iter().filter(|value| text(value) != "null").collect();
    !values.is_empty() && values.into_iter().all(|value| is_own(value, &scope, &own))
}

/// The locals whose every value, but `null`, is own data. A value may read a local declared before.
fn own_locals(locals: &[(String, Option<&SyntaxNode>)], scope: &Scope<'_>) -> HashSet<String> {
    let mut own: HashSet<String> = HashSet::new();
    for (name, _) in locals {
        let given: Vec<&SyntaxNode> = locals
            .iter()
            .filter(|(other, _)| other == name)
            .filter_map(|(_, value)| *value)
            .filter(|value| text(value) != "null")
            .collect();
        if !given.is_empty() && given.into_iter().all(|value| is_own(value, scope, &own)) {
            own.insert(name.clone());
        } else {
            own.remove(name);
        }
    }
    own
}

/// The returned expressions and the values given to the local variables, one entry for each
/// declaration and each assignment to a name.
fn collect<'a>(node: &'a SyntaxNode, returned: &mut Vec<&'a SyntaxNode>, locals: &mut Vec<(String, Option<&'a SyntaxNode>)>) {
    if DEFERRED.contains(&node.kind.as_str()) {
        return;
    }
    if node.kind == "statement" && node.children.first().is_some_and(|first| text(first) == "return") {
        returned.extend(child(node, EXPRESSION));
    }
    if node.kind == "variableDeclarator" {
        let id = child(node, "variableDeclaratorId").unwrap_or(node);
        locals.push((name_of(id), child(node, "variableInitializer").and_then(|initial| child(initial, EXPRESSION))));
    }
    if let [target, operator, value] = node.children.as_slice()
        && node.kind == EXPRESSION
        && text(operator) == "="
        && locals.iter().any(|(name, _)| *name == text(target))
    {
        locals.push((text(target), Some(value)));
    }
    node.children.iter().for_each(|next| collect(next, returned, locals));
}

fn is_own(value: &SyntaxNode, scope: &Scope<'_>, own: &HashSet<String>) -> bool {
    if child(value, "creator").is_some() || text(value) == "this" {
        return true;
    }
    if let Some(inner) = cast_of(value) {
        return is_own(inner, scope, own);
    }
    if is_own_constant(value, &scope.names.around) || is_static_result(value, scope) {
        return true;
    }
    if let Some(choices) = ternary(value) {
        return choices.into_iter().all(|choice| is_own(choice, scope, own));
    }
    let of_this = member_of_this(value);
    let member = of_this.unwrap_or(value);
    if let Some(call) = called(member) {
        return scope.methods.contains(&call);
    }
    let written = text(member);
    if of_this.is_some() || !scope.locals.contains(&written) {
        scope.names.fields.contains(written.as_str())
    } else {
        own.contains(&written)
    }
}

/// The member that `this.member` names.
fn member_of_this(value: &SyntaxNode) -> Option<&SyntaxNode> {
    match value.children.as_slice() {
        [this, _, member] if text(this) == "this" => Some(member),
        _ => None,
    }
}

/// The value a cast passes through.
fn cast_of(value: &SyntaxNode) -> Option<&SyntaxNode> {
    match value.children.as_slice() {
        [open, _, _, inner] if text(open) == "(" => Some(inner),
        _ => None,
    }
}

/// `Type.constant`, where `Type` is the class or one around it.
fn is_own_constant(value: &SyntaxNode, around: &HashSet<&str>) -> bool {
    matches!(value.children.as_slice(), [owner, _, constant]
        if constant.kind == "identifier" && around.contains(text(owner).as_str()))
}

/// `Type.method(...)`, which makes the object for its caller.
fn is_static_result(value: &SyntaxNode, scope: &Scope<'_>) -> bool {
    let [qualifier, dot, call] = value.children.as_slice() else { return false };
    let written = text(qualifier);
    let first = written.split('.').next().unwrap_or_default();
    text(dot) == "."
        && call.kind == "methodCall"
        && !scope.locals.contains(first)
        && !scope.names.fields.contains(first)
        && (scope.names.is_type)(&written)
}

/// The two results of `condition ? a : b`.
fn ternary(value: &SyntaxNode) -> Option<[&SyntaxNode; 2]> {
    match value.children.as_slice() {
        [_, question, yes, _, no] if text(question) == "?" => Some([yes, no]),
        _ => None,
    }
}

/// The name and argument count of an unqualified call.
fn called(node: &SyntaxNode) -> Option<(String, usize)> {
    let call = if node.kind == "methodCall" { node } else { child(node, "methodCall").filter(|_| node.children.len() == 1)? };
    let arguments = child(call, "arguments")
        .and_then(|list| child(list, "expressionList"))
        .map_or(0, |list| list.children.iter().filter(|c| c.kind == EXPRESSION).count());
    Some((name_of(call), arguments))
}
