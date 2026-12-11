//! A function that calls itself before anything can end it.
//!
//! shortcut: only a call that stands as a whole statement, a `let` initializer, the tail or a `return` value counts,
//! and a statement before it must hold no branch, loop, `?`, `return` or short-circuit; upgrade with the control-flow
//! graph when a recursion hidden behind a branch that both sides call is worth finding.
use super::Found;
use crate::domain::trees::{child, children, leaves, name, text};
use ward_analysis_api::domain::ir::SyntaxNode;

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

pub(super) fn scan(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, Home::Free, &mut found);
    found
}

fn visit(node: &SyntaxNode, home: Home, found: &mut Vec<Found>) {
    let inner = match node.kind.as_str() {
        "inherentImpl" => Home::Inherent,
        "traitImpl" => Home::TraitImpl,
        "trait_" => Home::Trait,
        "function_" => {
            found.extend(recursive_call(node, home));
            Home::Free
        }
        _ => home,
    };
    node.children.iter().for_each(|c| visit(c, inner, found));
}

fn recursive_call(function: &SyntaxNode, home: Home) -> Option<Found> {
    let own = name(child(function, "identifier")?);
    let statements = child(child(function, "blockExpression")?, "statements")?;
    for statement in statements.children.iter().filter(|s| s.kind != "comment") {
        if let Some(call) = expression_of(statement).and_then(|e| self_call(e, &own, home)) {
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
