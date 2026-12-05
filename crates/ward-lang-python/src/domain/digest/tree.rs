//! Finds nodes of a Python syntax tree and reads the text of their tokens.

use ward_analysis_api::domain::ir::{Span, SyntaxNode};

pub(super) const SINGLE: usize = 1;
pub(super) const OPEN_INDEX: &str = "'['";
const OPEN_CALL: &str = "'('";
const ATOM_EXPR: &str = "atom_expr";
const STRING: &str = "STRING";
const TEXT: &str = "text";

pub(super) fn is_call_trailer(node: &SyntaxNode) -> bool {
    node.kind == "trailer" && node.children.first().is_some_and(|open| open.kind == OPEN_CALL)
}

pub(super) fn text(node: &SyntaxNode) -> &str {
    node.fields.get(TEXT).map_or("", String::as_str)
}

/// The text of the tokens of the nodes, joined: `os.path.join` for its three parts.
pub(super) fn tokens(parts: &[SyntaxNode]) -> String {
    let mut joined = String::new();
    parts.iter().for_each(|part| leaves(part, &mut joined));
    joined
}

fn leaves(node: &SyntaxNode, joined: &mut String) {
    if node.children.is_empty() {
        joined.push_str(text(node));
    }
    node.children.iter().for_each(|child| leaves(child, joined));
}

/// The leaf that a chain of single-child nodes ends in, or the first node that branches.
pub(super) fn collapse(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while current.children.len() == SINGLE {
        current = &current.children[0];
    }
    current
}

/// Fills `path` with the nodes from `node` down to the first node, in tree order, that the test
/// accepts. The whole tree is searched, as the span of a block can be shorter than the statements
/// in it.
fn find<'t>(
    node: &'t SyntaxNode,
    accepts: &dyn Fn(&SyntaxNode) -> bool,
    path: &mut Vec<&'t SyntaxNode>,
) -> bool {
    path.push(node);
    if accepts(node) {
        return true;
    }
    for child in &node.children {
        if find(child, accepts, path) {
            return true;
        }
    }
    path.pop();
    false
}

/// The atom_expr that starts at the callee and calls it: the call trailer starts where it ends.
pub(super) fn path_to_call<'t>(
    root: &'t SyntaxNode,
    site: Span,
    path: &mut Vec<&'t SyntaxNode>,
) -> bool {
    find(
        root,
        &|node| {
            node.kind == ATOM_EXPR
                && node.span.start_offset() == site.start_offset()
                && node.children.iter().any(|part| is_call_at(part, site))
        },
        path,
    )
}

fn is_call_at(node: &SyntaxNode, site: Span) -> bool {
    is_call_trailer(node) && node.span.start_offset() == site.end_offset()
}

/// The leaf of the read, or the string leaf that holds it when it is read in an f-string.
pub(super) fn path_to_read<'t>(
    root: &'t SyntaxNode,
    read: Span,
    path: &mut Vec<&'t SyntaxNode>,
) -> bool {
    find(
        root,
        &|node| {
            node.children.is_empty()
                && node.span.start_offset() == read.start_offset()
                && node.span.end_offset() == read.end_offset()
        },
        path,
    ) || find(
        root,
        &|node| {
            node.children.is_empty()
                && node.kind == STRING
                && node.span.start_offset() <= read.start_offset()
                && node.span.end_offset() >= read.end_offset()
        },
        path,
    )
}
