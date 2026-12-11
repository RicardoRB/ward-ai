//! `unsafe` blocks that no `SAFETY:` comment explains.
use super::Found;
use crate::domain::trees::{leaves, text};
use ward_analysis_api::domain::ir::SyntaxNode;

const MARKER: &str = "safety:";

/// A run of comments on consecutive lines.
struct Group {
    first: usize,
    last: usize,
    explains: bool,
}

pub(super) fn scan(root: &SyntaxNode) -> Vec<Found> {
    let groups = groups(root);
    let mut found = Vec::new();
    visit(root, None, &groups, &mut found);
    found
}

fn groups(root: &SyntaxNode) -> Vec<Group> {
    let mut all = Vec::new();
    leaves(root, &mut all);
    let mut groups: Vec<Group> = Vec::new();
    for comment in all.into_iter().filter(|leaf| leaf.kind == "comment") {
        let (first, last) = (comment.span.start_line(), comment.span.end_line());
        let explains = text(comment).to_ascii_lowercase().contains(MARKER);
        match groups.last_mut() {
            Some(group) if first <= group.last + 1 => {
                group.last = group.last.max(last);
                group.explains |= explains;
            }
            _ => groups.push(Group { first, last, explains }),
        }
    }
    groups
}

/// `statement` is the first line of the statement that holds the node, when it has one.
fn visit(node: &SyntaxNode, statement: Option<usize>, groups: &[Group], found: &mut Vec<Found>) {
    if node.kind == "unsafeBlockExpression" && !explained(node.span.start_line(), statement, groups) {
        found.push(Found::sure(node.span));
    }
    for child in &node.children {
        let line = if node.kind == "statements" { Some(child.span.start_line()) } else { statement };
        visit(child, line, groups, found);
    }
}

/// Whether a comment group with the marker ends on or just above the block or its statement, or starts just inside
/// the block.
fn explained(block: usize, statement: Option<usize>, groups: &[Group]) -> bool {
    [Some(block), statement].into_iter().flatten().any(|line| {
        groups
            .iter()
            .any(|g| g.explains && (g.last + 1 == line || g.last == line || g.first == line + 1))
    })
}
