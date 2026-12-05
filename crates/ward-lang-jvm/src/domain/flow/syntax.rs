//! Reading the Java syntax tree for control flow: the parts of a node without comments, and the
//! shapes of expressions that split the flow.

use ward_analysis_api::domain::ir::SyntaxNode;

const BINARY_PARTS: usize = 3;
const TERNARY_PARTS: usize = 5;
const PRIMARY_PARTS: usize = 3;
const LOGICAL: [&str; 2] = ["&&", "||"];
const CALL_TOKENS: [&str; 2] = ["new", "throw"];
const ASSIGNMENTS: [&str; 12] = [
    "=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>=",
];

/// The children of `node` that are neither comments nor errors.
pub(super) fn parts(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .filter(|c| c.kind != "comment" && c.kind != "error")
        .collect()
}

/// The first of `parts` of `kind`.
pub(super) fn first_of<'a>(parts: &[&'a SyntaxNode], kind: &str) -> Option<&'a SyntaxNode> {
    parts.iter().copied().find(|p| p.kind == kind)
}

/// All of `parts` of `kind`.
pub(super) fn all_of<'a>(parts: &[&'a SyntaxNode], kind: &str) -> Vec<&'a SyntaxNode> {
    parts.iter().copied().filter(|p| p.kind == kind).collect()
}

/// The first part of `node` of `kind`.
pub(super) fn child_of<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    first_of(&parts(node), kind)
}

/// The text of the leaves below `node`, comments left out.
pub(super) fn text(node: &SyntaxNode) -> String {
    if node.kind == "comment" {
        return String::new();
    }
    if node.children.is_empty() {
        return node.fields.get("text").cloned().unwrap_or_default();
    }
    node.children.iter().map(text).collect()
}

/// `node` without the expression and parenthesis layers that wrap one part.
pub(super) fn unwrap(expression: &SyntaxNode) -> &SyntaxNode {
    let mut current = expression;
    loop {
        let inner = parts(current);
        if current.kind == "expression" && inner.len() == 1 {
            current = inner[0];
        } else if current.kind == "primary" && inner.len() == PRIMARY_PARTS && text(inner[0]) == "("
        {
            current = inner[1];
        } else {
            return current;
        }
    }
}

/// Whether `expression` is `a && b` or `a || b`.
pub(super) fn is_logical(expression: &SyntaxNode) -> bool {
    let inner = parts(expression);
    expression.kind == "expression"
        && inner.len() == BINARY_PARTS
        && LOGICAL.contains(&text(inner[1]).as_str())
}

/// The value of an assignment, or `expression` itself.
pub(super) fn assigned_value(expression: &SyntaxNode) -> &SyntaxNode {
    let inner = parts(expression);
    if expression.kind == "expression"
        && inner.len() == BINARY_PARTS
        && ASSIGNMENTS.contains(&text(inner[1]).as_str())
    {
        return unwrap(inner[2]);
    }
    expression
}

/// Whether `expression` is `c ? a : b`.
pub(super) fn is_ternary(expression: &SyntaxNode) -> bool {
    let inner = parts(expression);
    expression.kind == "expression" && inner.len() == TERNARY_PARTS && text(inner[1]) == "?"
}

/// Whether running `node` can throw: a call, a `new` or a `throw`, not inside a lambda.
pub(super) fn may_throw(node: &SyntaxNode) -> bool {
    if node.kind == "lambdaExpression" {
        return false;
    }
    if node.kind == "methodCall"
        || node.children.is_empty() && CALL_TOKENS.contains(&text(node).as_str())
    {
        return true;
    }
    node.children.iter().any(may_throw)
}
