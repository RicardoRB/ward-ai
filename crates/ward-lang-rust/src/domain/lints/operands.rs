//! Reads of binary and parenthesised expressions that several checks share.
use crate::domain::trees::{leaves, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The children of `node` that are not comments.
pub(super) fn code(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children.iter().filter(|c| c.kind != "comment").collect()
}

/// The left side, the operator and the right side of a binary expression.
pub(super) fn binary(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode, &SyntaxNode)> {
    if node.kind != "expression" {
        return None;
    }
    let parts = code(node);
    let [left, operator, right] = parts.as_slice() else { return None };
    let symbol = operator.kind == "comparisonOperator"
        || (operator.children.is_empty()
            && operator.kind.strip_prefix('\'').is_some_and(|name| !name.starts_with(char::is_alphabetic)));
    symbol.then_some((*left, *operator, *right))
}

/// The expression inside any parentheses and single-child expression wrappers around it.
pub(super) fn unparen(node: &SyntaxNode) -> &SyntaxNode {
    let parts = code(node);
    match parts.as_slice() {
        [only] if node.kind == "expression" && only.kind == "expression" => unparen(only),
        [open, inner, close] if open.kind == "'('" && close.kind == "')'" && inner.kind == "expression" => unparen(inner),
        _ => node,
    }
}

/// The spelling of an operator.
pub(super) fn symbol(operator: &SyntaxNode) -> String {
    text(operator)
}

/// The last name of what a call calls: the method, or the last segment of the path.
pub(super) fn called(node: &SyntaxNode) -> Option<String> {
    let open = node.children.iter().position(|c| c.kind == "'('")?;
    let callee = node.children.get(open.checked_sub(1)?)?;
    let mut all = Vec::new();
    leaves(callee, &mut all);
    all.iter().rev().find(|l| l.kind == "NON_KEYWORD_IDENTIFIER").map(|l| text(l))
}
