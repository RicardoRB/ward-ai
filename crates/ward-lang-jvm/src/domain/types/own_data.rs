//! Which methods of a source class only hand out what is theirs to give: every value they return
//! is the object itself, a field of the class or an object they made, directly, through a local or
//! through another method of the class that does the same. A caller of such a method reaches no stranger.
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

/// Marks the methods of `class` whose bodies hand out only own data.
pub(super) fn mark(class: &mut JvmClass, bodies: &[Body<'_>]) {
    let fields: HashSet<&str> = class.fields.iter().map(|field| field.name.as_str()).collect();
    let mut found: HashSet<(String, usize)> = HashSet::new();
    loop {
        let before = found.len();
        // Overloads of one parameter count are not told apart at a call, so all must qualify.
        let qualifying: Vec<bool> = bodies.iter().map(|body| hands_out(body.block, &fields, &found)).collect();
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
fn hands_out(block: &SyntaxNode, fields: &HashSet<&str>, methods: &HashSet<(String, usize)>) -> bool {
    let mut returned = Vec::new();
    let mut locals = Vec::new();
    collect(block, &mut returned, &mut locals);
    let mut own: HashSet<String> = HashSet::new();
    let declared: HashSet<String> = locals.iter().map(|(name, _)| name.clone()).collect();
    for (name, value) in locals {
        if value.is_some_and(|value| is_own(value, fields, methods, &own, &declared)) {
            own.insert(name);
        }
    }
    let values: Vec<&SyntaxNode> = returned.into_iter().filter(|value| text(value) != "null").collect();
    !values.is_empty() && values.into_iter().all(|value| is_own(value, fields, methods, &own, &declared))
}

/// The returned expressions and the local variables with their initial values.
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
    node.children.iter().for_each(|next| collect(next, returned, locals));
}

fn is_own(value: &SyntaxNode, fields: &HashSet<&str>, methods: &HashSet<(String, usize)>, own: &HashSet<String>, locals: &HashSet<String>) -> bool {
    if child(value, "creator").is_some() || is_this(value) {
        return true;
    }
    let parts = &value.children;
    if let Some(choices) = ternary(value) {
        return choices.into_iter().all(|choice| is_own(choice, fields, methods, own, locals));
    }
    let through_this = parts.len() == 3 && text(&parts[0]) == "this";
    let member = if through_this { &parts[2] } else { value };
    if let Some(call) = called(member) {
        return methods.contains(&call);
    }
    let written = text(member);
    if through_this || !locals.contains(&written) {
        fields.contains(written.as_str())
    } else {
        own.contains(&written)
    }
}

/// `this`, also behind a cast.
fn is_this(value: &SyntaxNode) -> bool {
    let cast = value.children.len() == 4 && text(&value.children[0]) == "(";
    text(value) == "this" || (cast && text(&value.children[3]) == "this")
}

/// The two results of `condition ? a : b`.
fn ternary(value: &SyntaxNode) -> Option<[&SyntaxNode; 2]> {
    let parts = &value.children;
    (parts.len() == 5 && text(&parts[1]) == "?").then(|| [&parts[2], &parts[4]])
}

/// The name and argument count of an unqualified call.
fn called(node: &SyntaxNode) -> Option<(String, usize)> {
    let call = if node.kind == "methodCall" { node } else { child(node, "methodCall").filter(|_| node.children.len() == 1)? };
    let arguments = child(call, "arguments")
        .and_then(|list| child(list, "expressionList"))
        .map_or(0, |list| list.children.iter().filter(|c| c.kind == EXPRESSION).count());
    Some((name_of(call), arguments))
}
