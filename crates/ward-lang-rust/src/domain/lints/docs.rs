//! Doc comments that document nothing: the ones before a statement, a tail expression or a match arm.
use super::Found;
use crate::domain::trees::{child, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// A doc comment before a statement, a tail expression or a match arm.
pub(crate) fn unused(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    let code: Vec<&SyntaxNode> = node.children.iter().collect();
    for (index, comment) in code.iter().enumerate().filter(|(_, c)| is_outer_doc(c)) {
        let following = code.iter().skip(index + 1).find(|next| next.kind != "comment");
        if following.is_some_and(|next| documents_nothing(next)) {
            found.push(Found::sure(comment.span));
        }
    }
    node.children.iter().for_each(|child| visit(child, found));
}

fn is_outer_doc(node: &SyntaxNode) -> bool {
    if node.kind != "comment" {
        return false;
    }
    let comment = text(node);
    let line = comment.strip_prefix("///").is_some_and(|rest| !rest.starts_with('/'));
    let block = comment.strip_prefix("/**").is_some_and(|rest| !rest.starts_with(['*', '/']));
    line || block
}

/// Whether the node is a statement or arm that no item owns, or the statement list that starts with one.
fn documents_nothing(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "matchArms" | "matchArm" | "expression" => true,
        "statement" => child(node, "letStatement").or_else(|| child(node, "expressionStatement")).is_some(),
        "statements" => node.children.iter().find(|c| c.kind != "comment").is_some_and(documents_nothing),
        _ => false,
    }
}
