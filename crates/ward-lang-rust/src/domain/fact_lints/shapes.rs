//! The shapes of calls and operators in a Rust expression tree, which the checks of the type facts
//! read: a call, a method call, a cast and a binary operation, each as its parts.
use crate::domain::trees::{child, children, find, name, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// A call `callee(arguments)`.
pub(super) struct Call<'a> {
    pub callee: &'a SyntaxNode,
    pub arguments: Vec<&'a SyntaxNode>,
}

/// A method call `receiver.name(arguments)`.
pub(super) struct MethodCall<'a> {
    pub receiver: &'a SyntaxNode,
    pub name: String,
    pub arguments: Vec<&'a SyntaxNode>,
}

/// Every node of `kind` at or below `node`, in source order, nested ones included.
pub(super) fn every<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    collect(node, kind, &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, kind: &str, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        found.push(node);
    }
    node.children.iter().for_each(|c| collect(c, kind, found));
}

fn arguments(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    child(node, "callParams").map(|params| children(params, "expression").collect()).unwrap_or_default()
}

/// The call that `node` is, when it is one.
pub(super) fn call(node: &SyntaxNode) -> Option<Call<'_>> {
    let [callee, open, ..] = node.children.as_slice() else { return None };
    (node.kind == "expression" && callee.kind == "expression" && open.kind == "'('").then(|| Call { callee, arguments: arguments(node) })
}

/// The method call that `node` is, when it is one.
pub(super) fn method_call(node: &SyntaxNode) -> Option<MethodCall<'_>> {
    let [receiver, dot, segment, open, ..] = node.children.as_slice() else { return None };
    let is_call = node.kind == "expression" && receiver.kind == "expression" && dot.kind == "'.'" && segment.kind == "pathExprSegment" && open.kind == "'('";
    is_call.then(|| MethodCall { receiver, name: find(segment, "identifier").map(name).unwrap_or_default(), arguments: arguments(node) })
}

/// The operand and the type of a cast `operand as type`.
pub(super) fn cast(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    let [operand, keyword, ty] = node.children.as_slice() else { return None };
    (node.kind == "expression" && keyword.kind == "'as'").then_some((operand, ty))
}

/// The operands and the operator of a binary operation `left op right`.
pub(super) fn binary(node: &SyntaxNode) -> Option<(&SyntaxNode, String, &SyntaxNode)> {
    let [left, operator, right] = node.children.as_slice() else { return None };
    let operands = left.kind == "expression" && right.kind == "expression";
    (node.kind == "expression" && operands && !matches!(operator.kind.as_str(), "'.'" | "'as'" | "'('")).then(|| (left, text(operator), right))
}

/// The expression in a parenthesized or single-child wrapper, looking through both.
pub(super) fn unwrapped(node: &SyntaxNode) -> &SyntaxNode {
    match node.children.as_slice() {
        [only] if only.kind == "expression" => unwrapped(only),
        [open, inner, close] if open.kind == "'('" && close.kind == "')'" && inner.kind == "expression" => unwrapped(inner),
        _ => node,
    }
}
