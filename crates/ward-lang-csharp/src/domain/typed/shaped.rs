//! The places of a file whose syntax tree has one of the shapes of a rule, for a typed rule that
//! reports a form only where the project has what it suggests.

use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::Shape;

/// The spans of the nodes of `kind` that have one of the `shapes`.
pub(super) fn shaped(root: &SyntaxNode, kind: &str, shapes: &[&str]) -> Vec<Span> {
    shaped_nodes(root, kind, shapes).into_iter().map(|node| node.span).collect()
}

/// The nodes of `kind` that have one of the `shapes`.
pub(super) fn shaped_nodes<'n>(root: &'n SyntaxNode, kind: &str, shapes: &[&str]) -> Vec<&'n SyntaxNode> {
    let shapes: Vec<Shape> = shapes.iter().filter_map(|shape| Shape::parse(shape).ok()).collect();
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if node.kind == kind && shapes.iter().any(|shape| shape.matches(node)) {
            found.push(node);
        }
        pending.extend(node.children.iter());
    }
    found
}
