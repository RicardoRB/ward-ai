//! A function that calls itself before anything can end it.
//!
//! shortcut: only a call that stands as a whole statement, a `let` initializer, the tail or a `return` value counts,
//! and a statement before it must hold no branch, loop, `?`, `return` or short-circuit; upgrade with the control-flow
//! graph when a recursion hidden behind a branch that both sides call is worth finding. In an impl of a generic trait
//! (`From<&str>`) a call reaches another impl of the trait when an argument has another type, so only a call that passes
//! the parameters on as they are counts; upgrade with the argument types of the facts when a converted argument of the
//! same type is worth finding.
use super::Found;
use crate::domain::trees::{all, child, children, find, leaves, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// What the file declares: its types, and the methods of its inherent impls. A call in a trait impl may reach an
/// inherent method of the same name, which the call resolves to first, so the impl counts only for a type the file
/// declares and whose inherent impls the file has.
struct Declared {
    types: BTreeSet<String>,
    inherent: BTreeSet<(String, String)>,
}

impl Declared {
    fn of(root: &SyntaxNode) -> Self {
        let mut types = BTreeSet::new();
        for kind in ["structStruct", "tupleStruct", "enumeration", "union_"] {
            types.extend(all(root, kind).into_iter().filter_map(|n| child(n, "identifier")).map(name));
        }
        let mut inherent = BTreeSet::new();
        for block in all(root, "inherentImpl") {
            let Some(owner) = impl_type(block) else { continue };
            let methods = all(block, "function_").into_iter().filter_map(|f| child(f, "identifier")).map(name);
            inherent.extend(methods.map(|method| (owner.clone(), method)));
        }
        Self { types, inherent }
    }

    fn resolves_to_the_trait(&self, owner: Option<&str>, method: &str) -> bool {
        owner.is_some_and(|ty| self.types.contains(ty) && !self.inherent.contains(&(ty.to_owned(), method.to_owned())))
    }
}

/// The last name of the type that an impl block is for.
fn impl_type(block: &SyntaxNode) -> Option<String> {
    let ty = children(block, "type_").next()?;
    find(ty, "typePathSegment").and_then(|segment| find(segment, "identifier")).map(name)
}

/// Where a function stands, which decides how it can name itself.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Home {
    Free,
    Inherent,
    TraitImpl,
    Trait,
}

const ESCAPES: [&str; 12] = [
    "'return'", "'?'", "'break'", "'continue'", "'if'", "'match'", "'while'", "'for'", "'loop'", "'&&'", "'||'", "'|'",
];

/// A function whose first reachable statement calls the function itself.
pub(crate) fn scan(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    let context = Context { owner: None, declared: &Declared::of(root), generic: false };
    visit(root, Home::Free, &context, &mut found);
    found
}

/// What encloses a function: the type of its impl, what the file declares, and whether the trait it belongs to has
/// generic parameters, so that a call of the same method may reach another impl of the trait.
struct Context<'a> {
    owner: Option<&'a str>,
    declared: &'a Declared,
    generic: bool,
}

/// Whether a trait, or the trait that an impl names, has generic parameters or arguments.
fn is_generic_trait(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "trait_" => child(node, "genericParams").is_some(),
        _ => child(node, "typePath").is_some_and(|path| find(path, "genericArgs").is_some()),
    }
}

fn visit(node: &SyntaxNode, home: Home, context: &Context, found: &mut Vec<Found>) {
    let own_owner = matches!(node.kind.as_str(), "inherentImpl" | "traitImpl").then(|| impl_type(node)).flatten();
    let in_trait = matches!(node.kind.as_str(), "traitImpl" | "trait_");
    let inner_context = Context {
        owner: own_owner.as_deref().or(context.owner),
        declared: context.declared,
        generic: if in_trait { is_generic_trait(node) } else { context.generic },
    };
    let inner = match node.kind.as_str() {
        "inherentImpl" => Home::Inherent,
        "traitImpl" => Home::TraitImpl,
        "trait_" => Home::Trait,
        "function_" => {
            let method = child(node, "identifier").map(name).unwrap_or_default();
            if home != Home::TraitImpl || context.declared.resolves_to_the_trait(context.owner, &method) {
                found.extend(recursive_call(node, home, context.generic));
            }
            Home::Free
        }
        _ => home,
    };
    node.children.iter().for_each(|c| visit(c, inner, &inner_context, found));
}

/// The names of the parameters after `self`, in order, when each is a plain name.
fn parameter_names(function: &SyntaxNode) -> Option<Vec<String>> {
    let list = child(function, "functionParameters").into_iter().flat_map(|p| children(p, "functionParam"));
    list.map(|param| {
        let pattern = child(child(param, "functionParamPattern")?, "pattern")?;
        find(pattern, "identifierPattern").and_then(|binding| child(binding, "identifier")).map(name)
    })
    .collect()
}

/// Whether the call hands the parameters of `function` on as they are, in order, so that every argument has the type
/// of the parameter and the call reaches the impl it stands in.
fn passes_parameters_on(call: &SyntaxNode, function: &SyntaxNode) -> bool {
    let arguments: Vec<String> = find(call, "callParams").map(|params| children(params, "expression").map(text).collect()).unwrap_or_default();
    parameter_names(function).is_some_and(|names| names == arguments)
}

fn recursive_call(function: &SyntaxNode, home: Home, generic: bool) -> Option<Found> {
    let own = name(child(function, "identifier")?);
    let statements = child(child(function, "blockExpression")?, "statements")?;
    for statement in statements.children.iter().filter(|s| s.kind != "comment") {
        let call = expression_of(statement).and_then(|e| self_call(e, &own, home));
        if let Some(call) = call.filter(|call| !generic || home == Home::Free || passes_parameters_on(call, function)) {
            return Some(match home {
                Home::TraitImpl | Home::Trait => Found::unsure(call.span),
                Home::Free | Home::Inherent => Found::sure(call.span),
            });
        }
        if escapes(statement) {
            return None;
        }
    }
    None
}

/// The expression that a statement evaluates: an expression statement, the initializer of a `let`, or a tail.
fn expression_of(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    if statement.kind == "expression" {
        return Some(statement);
    }
    let inner = child(statement, "expressionStatement").or_else(|| child(statement, "letStatement"))?;
    children(inner, "expression").last()
}

fn escapes(node: &SyntaxNode) -> bool {
    let mut all = Vec::new();
    leaves(node, &mut all);
    all.iter().any(|leaf| ESCAPES.contains(&leaf.kind.as_str()))
}

/// The call of `own` that `expression` is, looking through a `return`.
fn self_call<'a>(expression: &'a SyntaxNode, own: &str, home: Home) -> Option<&'a SyntaxNode> {
    let returned = match expression.children.as_slice() {
        [keyword, value] if keyword.kind == "'return'" => value,
        _ => expression,
    };
    let reaches = match returned.children.as_slice() {
        [callee, open, rest @ ..] if open.kind == "'('" => path_names(callee, own, home) && rest_is_plain(rest),
        [receiver, dot, segment, open, rest @ ..] if dot.kind == "'.'" && open.kind == "'('" => {
            home != Home::Free && text(receiver) == "self" && text(segment) == own && rest_is_plain(rest)
        }
        _ => false,
    };
    reaches.then_some(returned)
}

fn path_names(callee: &SyntaxNode, own: &str, home: Home) -> bool {
    let spelled = text(callee);
    match home {
        Home::Free => spelled == own,
        Home::Inherent | Home::TraitImpl | Home::Trait => spelled == format!("Self::{own}"),
    }
}

fn rest_is_plain(arguments: &[SyntaxNode]) -> bool {
    !arguments.iter().any(escapes)
}
