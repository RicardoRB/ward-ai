//! Tree helpers shared by the style checks: tokens by position, first leaves and named children.

use ward_analysis_api::domain::ir::SyntaxNode;

/// The kind of a comment node.
pub(super) const COMMENT: &str = "comment";
/// The start of a javadoc comment.
pub(super) const JAVADOC: &str = "/**";

/// The `text` field of a node, empty when it has none.
pub(super) fn raw_text(node: &SyntaxNode) -> &str {
    node.fields.get("text").map_or("", String::as_str)
}

/// Whether the node covers at least one code point.
pub(super) const fn is_nonempty(node: &SyntaxNode) -> bool {
    node.span.start_offset() < node.span.end_offset()
}

/// Whether the node is a comment that opens with `/**`.
pub(super) fn is_javadoc(node: &SyntaxNode) -> bool {
    node.kind == COMMENT && raw_text(node).starts_with(JAVADOC)
}

/// The first token of a node that covers text, following the first non-empty child at each level;
/// the node itself when no child covers text.
pub(super) fn first_leaf(node: &SyntaxNode) -> &SyntaxNode {
    if node.children.is_empty() {
        return node;
    }
    node.children
        .iter()
        .find(|child| is_nonempty(child))
        .map_or(node, first_leaf)
}

/// The first `Identifier` token at or below `node`, in source order.
pub(super) fn first_identifier(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == "Identifier" {
        return Some(node);
    }
    node.children.iter().find_map(first_identifier)
}

/// The children of `node` that are not comments, in source order.
pub(super) fn code(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .filter(|child| child.kind != COMMENT)
        .collect()
}

/// The first direct child of `node` of `kind`.
pub(super) fn child_of_kind<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

/// Whether `node` has a direct child of `kind`.
pub(super) fn has_child(node: &SyntaxNode, kind: &str) -> bool {
    child_of_kind(node, kind).is_some()
}

/// Whether the node has a token child with this text, such as the `=` of a declaration.
pub(super) fn has_token(node: &SyntaxNode, text: &str) -> bool {
    node.children.iter().any(|child| {
        child.children.is_empty() && child.fields.get("text").is_some_and(|t| t == text)
    })
}

/// The ancestor `level` steps above the parent (0 is the parent).
pub(super) fn up<'t>(ancestors: &[&'t SyntaxNode], level: usize) -> &'t SyntaxNode {
    ancestors[ancestors.len() - 1 - level]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    fn token(kind: &str, value: &str, start: usize) -> SyntaxNode {
        let span = Span::new(
            1,
            start + 1,
            1,
            start + value.len(),
            start,
            start + value.len(),
        )
        .expect("span");
        let mut node = SyntaxNode::leaf(kind.to_owned(), span);
        node.fields.insert("text", value.to_owned());
        node
    }

    #[test]
    fn the_first_leaf_skips_empty_children() {
        let mut node = SyntaxNode::leaf("x", Span::NOWHERE);
        node.children = vec![
            SyntaxNode::leaf("empty", Span::NOWHERE),
            token("Identifier", "a", 0),
        ].into();
        assert_eq!(raw_text(first_leaf(&node)), "a");
        assert!(first_identifier(&node).is_some());
        assert!(has_token(&node, "a"));
        assert!(has_child(&node, "empty"));
        assert_eq!(code(&node).len(), 2);
        assert!(!is_javadoc(&node));
        let parents = [&node];
        assert_eq!(up(&parents, 0).kind, "x");
    }
}
