//! Small readers of the TypeScript and JavaScript syntax tree that the smell checks share.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{COMMENT_KIND, leaf_text, leaves};

/// The direct children of `node` of one kind.
pub(super) fn children_of<'a>(node: &'a SyntaxNode, kind: &'a str) -> impl Iterator<Item = &'a SyntaxNode> {
    node.children.iter().filter(move |child| child.kind == kind)
}

/// The first direct child of `node` of one kind.
pub(super) fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

/// The texts of the token leaves below `node`, in source order, comments left out.
pub(super) fn words(node: &SyntaxNode) -> Vec<&str> {
    leaves(node).into_iter().map(leaf_text).collect()
}

/// Whether the tree below `node` holds a comment.
pub(super) fn holds_comment(node: &SyntaxNode) -> bool {
    node.kind == COMMENT_KIND || node.children.iter().any(holds_comment)
}

/// The statements of a `functionBody`, in order.
pub(super) fn statements(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    children_of(body, "sourceElements")
        .flat_map(|list| children_of(list, "sourceElement"))
        .flat_map(|element| children_of(element, "statement"))
        .filter_map(|statement| statement.children.first())
        .collect()
}
