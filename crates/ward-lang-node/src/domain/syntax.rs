//! Reading the TypeScript and JavaScript syntax tree: the parts of a node without its comments, its
//! text, and its leaves.

use ward_analysis_api::domain::ir::SyntaxNode;

const COMMENT: &str = "comment";
const ERROR: &str = "error";
const TEXT: &str = "text";

/// The children of `node` that are neither comments nor error nodes.
#[must_use]
pub fn parts(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .filter(|child| child.kind != COMMENT && child.kind != ERROR)
        .collect()
}

/// Whether `test`, as a loop condition, always holds: `true` or `1`.
#[must_use]
pub fn always_holds(test: &SyntaxNode) -> bool {
    matches!(text(test).as_str(), "true" | "1")
}

/// The first of `parts` of `kind`.
#[must_use]
pub fn first_of<'t>(parts: &[&'t SyntaxNode], kind: &str) -> Option<&'t SyntaxNode> {
    parts.iter().copied().find(|part| part.kind == kind)
}

/// Every one of `parts` of `kind`.
#[must_use]
pub fn all_of<'t>(parts: &[&'t SyntaxNode], kind: &str) -> Vec<&'t SyntaxNode> {
    parts
        .iter()
        .copied()
        .filter(|part| part.kind == kind)
        .collect()
}

/// The source text of `node`: its tokens joined without the comments.
#[must_use]
pub fn text(node: &SyntaxNode) -> String {
    let mut out = String::new();
    append_text(node, &mut out);
    out
}

fn append_text(node: &SyntaxNode, out: &mut String) {
    if node.kind == COMMENT {
        return;
    }
    if node.children.is_empty() {
        out.push_str(leaf_text(node));
    }
    for child in &node.children {
        append_text(child, out);
    }
}

/// Whether the text of `node` is one of `words`. It reads no further than the longest word, so asking
/// it at every level of a deep tree stays cheap.
#[must_use]
pub fn reads(node: &SyntaxNode, words: &[&str]) -> bool {
    let longest = words.iter().map(|word| word.len()).max().unwrap_or(0);
    let mut out = String::new();
    append_within(node, longest, &mut out) && words.contains(&out.as_str())
}

/// Appends the text of `node`, or stops and answers false once `out` is longer than `longest`.
fn append_within(node: &SyntaxNode, longest: usize, out: &mut String) -> bool {
    if node.kind == COMMENT {
        return true;
    }
    if node.children.is_empty() {
        out.push_str(leaf_text(node));
    }
    out.len() <= longest && node.children.iter().all(|child| append_within(child, longest, out))
}

/// The text of a token, empty for an inner node.
#[must_use]
pub fn leaf_text(node: &SyntaxNode) -> &str {
    node.fields.get(TEXT).map_or("", String::as_str)
}

/// The tokens under `root`, in source order, without the comments.
#[must_use]
pub fn leaves(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_leaves(root, &mut found);
    found
}

fn collect_leaves<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    if node.kind == COMMENT {
        return;
    }
    if node.fields.contains_key(TEXT) {
        found.push(node);
    }
    for child in &node.children {
        collect_leaves(child, found);
    }
}

/// The first direct child of `node` of `kind`, comments included.
#[must_use]
pub fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    fn token(kind: &str, value: &str) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(kind.to_owned(), Span::NOWHERE);
        node.fields.insert(TEXT.to_owned(), value.to_owned());
        node
    }

    #[test]
    fn the_text_and_parts_leave_the_comments_out() {
        let mut node = SyntaxNode::leaf("singleExpression", Span::NOWHERE);
        node.children = vec![
            token("Identifier", "a"),
            token(COMMENT, "/* x */"),
            token("'+'", "+"),
        ].into();
        assert_eq!(text(&node), "a+");
        assert_eq!(parts(&node).len(), 2);
        assert_eq!(leaves(&node).len(), 2);
        assert!(first_of(&parts(&node), "'+'").is_some());
        assert_eq!(all_of(&parts(&node), "Identifier").len(), 1);
        assert!(child(&node, COMMENT).is_some());
        assert!(reads(&node, &["a", "a+"]) && !reads(&node, &["a"]) && !reads(&node, &["a+b"]));
    }
}
