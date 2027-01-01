//! Which branch of an `if` only runs in development.

use super::chain::{Link, sole_chain};
use crate::domain::syntax::{has_token, sole_descendant};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The number, from 0, of the branch of an `if` with `condition` that only runs in development: the
/// first for `x.IsDevelopment()`, alone or joined with `&&`, the second for `!x.IsDevelopment()`.
pub fn branch(condition: &SyntaxNode) -> Option<usize> {
    let node = unwrapped(condition);
    if node.kind == "unary_expression" && node.children.first().is_some_and(|c| sole_descendant(c, "logical_negation_operator").is_some()) {
        return node.children.last().filter(|inner| is_development_call(inner)).map(|_| 1);
    }
    conjunction_names_development(node).then_some(0)
}

fn unwrapped(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while current.children.len() == 1 {
        current = &current.children[0];
    }
    current
}

fn conjunction_names_development(node: &SyntaxNode) -> bool {
    let node = unwrapped(node);
    if node.kind == "operator_expression" && has_token(node, "&&") {
        return node.children.iter().any(conjunction_names_development);
    }
    is_development_call(node)
}

fn is_development_call(node: &SyntaxNode) -> bool {
    sole_chain(node).is_some_and(|chain| matches!(chain.links.as_slice(), [.., Link::Member(m, _), Link::Call(_)] if m == "IsDevelopment"))
}
