//! Reading the shaped Java tree: children by kind and the text of a node.
use ward_analysis_api::domain::ir::SyntaxNode;

pub(crate) fn children<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    node.children.iter().filter(|c| c.kind == kind).collect()
}

pub(crate) fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

pub(crate) fn find<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    if node.kind == kind {
        return Some(node);
    }
    node.children.iter().find_map(|c| find(c, kind))
}

/// The text of a token node, empty for a node with children.
pub(crate) fn token(node: &SyntaxNode) -> &str {
    node.fields.get("text").map_or("", String::as_str)
}

pub(crate) fn has_token(node: &SyntaxNode, text: &str) -> bool {
    node.children.iter().any(|c| c.children.is_empty() && token(c) == text)
}

/// All the text under a node, comments left out.
pub(crate) fn text(node: &SyntaxNode) -> String {
    let mut out = String::new();
    append(node, &mut out);
    out
}

fn append(node: &SyntaxNode, out: &mut String) {
    if node.kind == "comment" {
        return;
    }
    if node.children.is_empty() {
        out.push_str(token(node));
    } else {
        node.children.iter().for_each(|c| append(c, out));
    }
}

/// The text of the identifier child of `node`, or of `node` itself.
pub(crate) fn name_of(node: &SyntaxNode) -> String {
    text(child(node, "identifier").unwrap_or(node))
}

/// How many `[` tokens are direct children of `node`.
pub(crate) fn dimensions(node: &SyntaxNode) -> usize {
    node.children.iter().filter(|c| token(c) == "[").count()
}

/// The leaf tokens under `node`, comments left out.
pub(crate) fn tokens(node: &SyntaxNode) -> Vec<String> {
    if node.kind == "comment" {
        return Vec::new();
    }
    if node.children.is_empty() {
        return vec![token(node).to_owned()];
    }
    node.children.iter().flat_map(tokens).collect()
}

/// The dotted names of an `identifier` node.
pub(crate) fn segments(identifier: &SyntaxNode) -> Vec<String> {
    tokens(identifier).into_iter().filter(|token| token != ".").collect()
}
