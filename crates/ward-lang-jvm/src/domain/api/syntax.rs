//! Reading the shaped Java tree: children by kind and the text of a node.

use ward_analysis_api::domain::ir::SyntaxNode;

const COMMENT: &str = "comment";
const TEXT: &str = "text";

pub(super) fn children<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    node.children.iter().filter(|c| c.kind == kind).collect()
}

pub(super) fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

pub(super) fn find<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    if node.kind == kind {
        return Some(node);
    }
    node.children.iter().find_map(|c| find(c, kind))
}

pub(super) fn token(node: &SyntaxNode) -> &str {
    node.fields.get(TEXT).map_or("", String::as_str)
}

pub(super) fn has_token(node: &SyntaxNode, text: &str) -> bool {
    node.children
        .iter()
        .any(|c| c.children.is_empty() && token(c) == text)
}

pub(super) fn text(node: &SyntaxNode) -> String {
    let mut out = String::new();
    append(node, &mut out);
    out
}

fn append(node: &SyntaxNode, out: &mut String) {
    if node.kind == COMMENT {
        return;
    }
    if node.children.is_empty() {
        out.push_str(token(node));
        return;
    }
    node.children.iter().for_each(|c| append(c, out));
}

/// The text of the identifier child of `node`, or of `node` itself.
pub(super) fn name_of(node: &SyntaxNode) -> String {
    text(child(node, "identifier").unwrap_or(node))
}
