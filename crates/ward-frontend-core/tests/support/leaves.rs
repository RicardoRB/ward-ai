//! Helper the tree tests of the ANTLR-shaped languages share.

use ward_analysis_api::domain::ir::SyntaxNode;

/// The text of every token of the tree, in order.
pub fn collect(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.children.is_empty() {
        out.push(node.fields["text"].clone());
    }
    for child in &node.children {
        collect(child, out);
    }
}
