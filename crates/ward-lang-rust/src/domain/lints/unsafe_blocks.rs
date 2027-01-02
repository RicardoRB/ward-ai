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

/// An `unsafe` block without a `SAFETY:` comment above it.
pub(crate) fn scan(root: &SyntaxNode) -> Vec<Found> {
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

/// Every `SAFETY:` comment right above a statement or item that holds no `unsafe` and stands outside unsafe code.
pub(crate) fn unnecessary_safety_comment(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit_comments(root, false, &mut found);
    found
}

fn visit_comments(node: &SyntaxNode, in_unsafe: bool, found: &mut Vec<Found>) {
    let inside = in_unsafe || opens_unsafe(node);
    if !inside {
        for pair in node.children.windows(2) {
            // the first statement of a block is the first child of `statements`, which follows the comment
            let comment = &pair[0];
            let next = if pair[1].kind == "statements" { pair[1].children.iter().find(|c| c.kind != "comment") } else { Some(&pair[1]) };
            let Some(next) = next else { continue };
            let owner = ["statement", "item"].contains(&next.kind.as_str());
            let adjacent = next.span.start_line() <= comment.span.end_line() + 1;
            if owner && adjacent && is_safety_comment(comment) && !mentions_unsafe(next) {
                found.push(Found::sure(comment.span));
            }
        }
    }
    node.children.iter().for_each(|child| visit_comments(child, inside, found));
}

fn is_safety_comment(node: &SyntaxNode) -> bool {
    let written = text(node);
    let plain = node.kind == "comment" && written.starts_with("//") && !written.starts_with("///") && !written.starts_with("//!");
    plain && written.trim_start_matches('/').trim().to_ascii_lowercase().starts_with(MARKER)
}

/// Whether the node is code where unsafe operations need no block of their own.
fn opens_unsafe(node: &SyntaxNode) -> bool {
    node.kind == "unsafeBlockExpression"
        || node.children.iter().any(|c| c.kind == "'unsafe'" || (c.kind == "functionQualifiers" && has_unsafe(c)))
}

/// Whether the node holds an `unsafe` keyword or a macro call, whose expansion could hold one.
fn mentions_unsafe(node: &SyntaxNode) -> bool {
    has_unsafe(node) || node.find_kind("macroInvocation").is_some() || node.find_kind("macroInvocationSemi").is_some()
}

fn has_unsafe(node: &SyntaxNode) -> bool {
    node.kind == "'unsafe'" || node.children.iter().any(has_unsafe)
}
