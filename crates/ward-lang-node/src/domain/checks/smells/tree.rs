//! Small readers of the TypeScript and JavaScript syntax tree that the smell checks share.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{COMMENT_KIND, leaf_text, leaves};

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
    body.children_of("sourceElements")
        .flat_map(|list| list.children_of("sourceElement"))
        .flat_map(|element| element.children_of("statement"))
        .filter_map(|statement| statement.children.first())
        .collect()
}
