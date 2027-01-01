//! A check must reach the tree of a related file only through [`RelatedFiles::tree`](super::RelatedFiles::tree),
//! which records the ask so that the key of the unit holds the tree. These tests fail when the
//! views get a new field, or `views.rs` a new line that names the tree type: record the ask on the
//! new way, then add it here.

use super::{FlowView, UnitViews};
use std::sync::Arc;

/// Every line of `views.rs` that names the tree type, outside its imports and tests.
const TREE_LINES: [&str; 7] = [
    "pub fn creates_dom_from_jsx(&self, unit: &SourceUnit, tree: &SyntaxNode) -> bool {",
    "tree: Mutex<Weak<SyntaxNode>>,",
    "fn tree(&self) -> Arc<SyntaxNode> {",
    "pub(crate) fn is_comment(node: &SyntaxNode) -> bool {",
    "fn without_comments(node: &mut SyntaxNode) {",
    "tree: OnceCell<Arc<SyntaxNode>>,",
    "pub fn tree(&self, at: usize) -> &SyntaxNode {",
];

#[test]
fn no_new_line_of_the_views_hands_out_a_syntax_tree() {
    let source = include_str!("../views.rs");
    let code = source.split("#[cfg(test)]").next().expect("code");
    let found: Vec<&str> = code.lines().map(str::trim).filter(|line| line.contains("SyntaxNode") && !line.starts_with("use ") && !line.starts_with("//")).collect();
    assert_eq!(found, TREE_LINES);
}

/// Names every field, so that a new one does not compile until it is looked at.
#[test]
fn every_field_of_the_views_is_one_that_holds_no_unrecorded_tree() {
    let UnitViews { scopes, flow, work, types } = UnitViews::default();
    let FlowView { graphs, related, files, taint } = FlowView::default();
    assert!(scopes.is_none() && flow.is_none() && types.is_none() && graphs.is_empty() && files.is_empty());
    assert_eq!((related.iter().count(), Arc::strong_count(&taint), *work.once(|| 1_u8)), (0, 1, 1));
}
