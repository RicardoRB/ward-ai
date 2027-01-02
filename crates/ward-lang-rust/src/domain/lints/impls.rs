//! Inherent `impl` blocks of one type that stand side by side in one scope.
use super::Found;
use crate::domain::trees::text;
use ward_analysis_api::domain::ir::SyntaxNode;

/// An inherent `impl` of a type that an earlier `impl` block of the same scope already names.
pub(crate) fn multiple_inherent(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(scope: &SyntaxNode, found: &mut Vec<Found>) {
    let mut seen: Vec<String> = Vec::new();
    for item in scope.children_of("item").filter(|item| !gated(item)) {
        let Some(implementation) = inherent_impl(item) else { continue };
        let written = implementation.child("type_").map(text).unwrap_or_default();
        if seen.contains(&written) {
            found.push(Found::sure(item.span));
        } else {
            seen.push(written);
        }
    }
    scope.children.iter().for_each(|node| visit(node, found));
}

fn inherent_impl(item: &SyntaxNode) -> Option<&SyntaxNode> {
    item.child("visItem")?.child("implementation")?.child("inherentImpl")
}

/// Whether the item carries a `cfg` attribute, so that its twin may be compiled instead.
fn gated(item: &SyntaxNode) -> bool {
    item.children_of("outerAttribute").any(|attribute| text(attribute).starts_with("#[cfg"))
}
