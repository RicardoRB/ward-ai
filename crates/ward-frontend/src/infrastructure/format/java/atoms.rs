//! The tokens and comments of a source in order, each with the whitespace that came before it.

use ward_analysis_api::domain::ir::SyntaxNode;

/// The text of a leaf is stored under this field; a rule has none.
const TEXT_FIELD: &str = "text";
const EOF_KIND: &str = "EOF";
const COMMENT_KIND: &str = "comment";
const LINE_COMMENT_START: &str = "//";

/// One code token or comment, with the whitespace that came before it in the source.
#[derive(Debug, Clone)]
pub(super) struct Atom {
    pub(super) text: String,
    pub(super) kind: String,
    pub(super) line: usize,
    /// The line breaks in the whitespace before the token.
    pub(super) newlines: usize,
    /// Whether any whitespace came before the token.
    pub(super) gap_space: bool,
}

impl Atom {
    pub(super) fn is_comment(&self) -> bool {
        self.kind == COMMENT_KIND
    }

    /// A line comment, which must end its line.
    pub(super) fn is_line_comment(&self) -> bool {
        self.is_comment() && self.text.starts_with(LINE_COMMENT_START)
    }
}

/// A leaf of the tree before its gap is known.
struct Leaf<'a> {
    start: usize,
    node: &'a SyntaxNode,
}

/// Whether a node is a token or a comment, not a rule.
pub(super) fn is_leaf(node: &SyntaxNode) -> bool {
    node.fields.contains_key(TEXT_FIELD)
}

/// Whether a leaf is the end of file marker.
pub(super) fn is_eof(node: &SyntaxNode) -> bool {
    node.kind == EOF_KIND
}

/// Whether a leaf is a comment.
pub(super) fn is_comment(node: &SyntaxNode) -> bool {
    node.kind == COMMENT_KIND
}

/// The text of a leaf.
pub(super) fn text_of(node: &SyntaxNode) -> &str {
    node.fields.get(TEXT_FIELD).map_or("", String::as_str)
}

/// Turns the tokens and comments of a tree into atoms, in source order.
/// The start offset of each atom comes back beside them.
pub(super) fn of(source: &str, tree: &SyntaxNode) -> (Vec<Atom>, Vec<usize>) {
    let chars: Vec<char> = source.chars().collect();
    let mut leaves = Vec::new();
    collect(tree, &mut leaves);
    leaves.sort_by_key(|leaf| leaf.start);
    let mut atoms = Vec::with_capacity(leaves.len());
    let starts: Vec<usize> = leaves.iter().map(|leaf| leaf.start).collect();
    let mut end = 0;
    for leaf in leaves {
        let text = text_of(leaf.node);
        let gap = chars.get(end..leaf.start).unwrap_or(&[]);
        atoms.push(Atom {
            text: text.to_owned(),
            kind: leaf.node.kind.to_string(),
            line: leaf.node.span.start_line(),
            newlines: gap.iter().filter(|c| **c == '\n').count(),
            gap_space: !gap.is_empty(),
        });
        end = leaf.start + text.chars().count();
    }
    (atoms, starts)
}

fn collect<'a>(node: &'a SyntaxNode, leaves: &mut Vec<Leaf<'a>>) {
    if is_leaf(node) {
        if !is_eof(node) {
            leaves.push(Leaf {
                start: node.span.start_offset(),
                node,
            });
        }
        return;
    }
    for child in &node.children {
        collect(child, leaves);
    }
}
