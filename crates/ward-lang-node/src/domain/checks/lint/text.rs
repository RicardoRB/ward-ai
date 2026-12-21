//! Reading the text and the tokens of TypeScript syntax nodes for the typescript-eslint checks, as
//! the Java `SyntaxText` does: every leaf counts, comments included, except the end-of-file token.

use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The parts of an infix expression: left, operator, right.
pub(super) const INFIX_PARTS: usize = 3;
/// The parts of a declaration with a type: name, annotation, operator, initializer.
pub(super) const TYPED_DECLARATION_PARTS: usize = 4;
/// The kind the frontend gives a comment.
pub(super) const COMMENT: &str = "comment";

const TEXT: &str = "text";
const EOF: &str = "<EOF>";

/// The text of a leaf, empty when it has none.
fn leaf_text(leaf: &SyntaxNode) -> &str {
    leaf.fields.get(TEXT).map_or("", String::as_str)
}

/// The text of a node: the text of its leaves joined without separators.
pub(super) fn text_of(node: &SyntaxNode) -> String {
    leaves(node).into_iter().map(leaf_text).collect()
}

/// Whether `node` is the token `text`, a leaf of the grammar.
pub(super) fn is_token(node: Option<&SyntaxNode>, text: &str) -> bool {
    node.is_some_and(|node| {
        node.children.is_empty() && node.fields.get(TEXT).is_some_and(|value| value == text)
    })
}

/// Whether `node` has a direct child that is the token `text`.
pub(super) fn has_token(node: &SyntaxNode, text: &str) -> bool {
    node.children
        .iter()
        .any(|child| is_token(Some(child), text))
}

/// The direct children of `kind`, in order.
pub(super) fn children_of<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    node.children
        .iter()
        .filter(|child| child.kind == kind)
        .collect()
}

/// The nodes of `kind` in `root`, `root` included, in source order.
pub(super) fn nodes_of<'a>(root: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    let mut out = Vec::new();
    collect(root, kind, &mut out);
    out
}

fn collect<'a>(node: &'a SyntaxNode, kind: &str, out: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        out.push(node);
    }
    node.children
        .iter()
        .for_each(|child| collect(child, kind, out));
}

/// The last child of a node, if any.
pub(super) fn last(node: &SyntaxNode) -> Option<&SyntaxNode> {
    node.children.last()
}

/// The leaves of a node in source order, without the end-of-file token.
pub(super) fn leaves(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    gather(node, &mut out);
    out
}

fn gather<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    if node.children.is_empty() {
        if leaf_text(node) != EOF {
            out.push(node);
        }
        return;
    }
    node.children.iter().for_each(|child| gather(child, out));
}

/// The line of the first leaf that is not a comment, or the largest line when there is none.
pub(super) fn first_code_line(root: &SyntaxNode) -> usize {
    leaves(root)
        .into_iter()
        .find(|leaf| leaf.kind != COMMENT)
        .map_or(usize::MAX, |leaf| leaf.span.start_line())
}

/// Whether `inner` lies within one of `outers`, by offset.
pub(super) fn is_within(inner: &Span, outers: &[Span]) -> bool {
    outers.iter().any(|outer| {
        outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
    })
}

/// The number of UTF-16 units of `text`, which is what a Java string's length counts.
pub(super) fn java_length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text` without the leading and trailing characters up to the space, like `String#trim`.
pub(super) fn java_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c <= ' ')
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(crate) fn token(kind: &str, value: &str) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(kind.to_owned(), Span::NOWHERE);
        node.fields.insert(TEXT.to_owned(), value.to_owned());
        node
    }

    pub(crate) fn rule(kind: &str, children: Vec<SyntaxNode>) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(kind.to_owned(), Span::NOWHERE);
        node.children = children.into();
        node
    }

    #[test]
    fn the_text_keeps_comments_and_leaves_out_the_end_of_file() {
        let node = rule(
            "program",
            vec![
                token("Identifier", "a"),
                token(COMMENT, "/*x*/"),
                token("EOF", EOF),
            ],
        );
        assert_eq!(text_of(&node), "a/*x*/");
        assert_eq!(leaves(&node).len(), 2);
        assert!(is_token(node.children.first(), "a"));
        assert!(has_token(&node, "/*x*/"));
        assert!(!is_token(Some(&node), "a"));
        assert!(!is_token(None, "a"));
    }

    #[test]
    fn the_java_string_helpers_count_and_trim_like_java() {
        assert_eq!(java_length("a\u{1F600}"), 3);
        assert_eq!(java_trim("\t x \u{1}"), "x");
    }
}
