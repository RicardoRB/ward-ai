//! The syntax nodes that the tests of the conditions build.
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// A node of `kind` over `children`, or a leaf with `text` when it has none.
pub(super) fn node(kind: &str, text: &str, children: Vec<SyntaxNode>) -> SyntaxNode {
    let mut node = SyntaxNode::leaf(kind.to_owned(), Span::new(1, 1, 1, 1, 0, 1).expect("span"));
    if children.is_empty() {
        node.fields.insert("text", text.to_owned());
    }
    node.children = children.into();
    node
}
