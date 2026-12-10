//! The Kotlin checks of the `linter` family: ktlint standard checks that read the tree, the file
//! name or comments. The comment checks are in `comments`.
mod comments;
mod declarations;

pub use comments::{ConsecutiveCommentsCheck, KdocPlacementCheck, SingleLineBlockCommentCheck};
pub use declarations::{
    BackingPropertyNamingCheck, EmptyFileCheck, FilenameCheck, FunctionExpressionBodyCheck,
    StringTemplateCheck, TrailingLambdaParenthesesCheck, UnitReturnCheck,
};

use ward_analysis_api::domain::ir::SyntaxNode;

/// The first child of `node` of `kind`.
fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

/// The index of `node` among `siblings`, by identity.
fn index_of(siblings: &[SyntaxNode], node: &SyntaxNode) -> Option<usize> {
    siblings.iter().position(|s| std::ptr::eq(s, node))
}
