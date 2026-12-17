//! Method calls that clamp a value between two integer literals.
use super::{Found, ranges};
use crate::domain::trees::text;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Every `x.max(a).min(b)` with `b < a`, and every `x.min(a).max(b)` with `b > a`: the result is always the outer bound.
pub(super) fn min_max(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    if node.kind == "expression" && is_inverted(node) {
        found.push(Found::sure(node.span));
    }
    node.children.iter().for_each(|child| visit(child, found));
}

fn is_inverted(node: &SyntaxNode) -> bool {
    let Some((outer, outer_bound)) = bound_call(node) else { return false };
    let Some(inner) = node.children.first().and_then(bound_call) else { return false };
    match (inner.0.as_str(), outer.as_str()) {
        ("max", "min") => outer_bound < inner.1,
        ("min", "max") => outer_bound > inner.1,
        _ => false,
    }
}

/// The method name and the integer literal of a call `receiver.min(literal)` or `receiver.max(literal)`.
fn bound_call(node: &SyntaxNode) -> Option<(String, u128)> {
    let [_, dot, segment, open, params, close] = node.children.as_slice() else { return None };
    let shaped = dot.kind == "'.'" && segment.kind == "pathExprSegment" && open.kind == "'('" && close.kind == "')'";
    let name = text(segment);
    if !shaped || params.kind != "callParams" || !matches!(name.as_str(), "min" | "max") {
        return None;
    }
    let [argument] = params.children.as_slice() else { return None };
    ranges::literal(argument).map(|bound| (name, bound))
}
