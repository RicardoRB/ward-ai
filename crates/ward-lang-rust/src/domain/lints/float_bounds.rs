//! An out-of-range test against a float constant of the file: NaN passes neither side, so it is not the negation of
//! a range.
use crate::domain::trees::{all, child, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The `||` expressions of the file that compare with a constant of type `f32` or `f64`.
pub fn float_constant_bounds(root: &SyntaxNode) -> Vec<Span> {
    let floats: BTreeSet<String> = all(root, "constantItem")
        .into_iter()
        .filter(|item| child(item, "type_").is_some_and(|t| matches!(text(t).as_str(), "f32" | "f64")))
        .filter_map(|item| child(item, "identifier").map(text))
        .collect();
    let mut found = Vec::new();
    if !floats.is_empty() {
        visit(root, &floats, &mut found);
    }
    found
}

fn visit(node: &SyntaxNode, floats: &BTreeSet<String>, found: &mut Vec<Span>) {
    if node.kind == "expression" && child(node, "'||'").is_some() {
        let compares = node.children.iter().filter(|side| side.kind == "expression");
        let mut bounds = compares.filter_map(|side| side.children.iter().rfind(|c| c.kind == "expression"));
        if bounds.any(|bound| floats.contains(text(bound).rsplit("::").next().unwrap_or_default())) {
            found.push(node.span);
        }
    }
    node.children.iter().for_each(|c| visit(c, floats, found));
}
