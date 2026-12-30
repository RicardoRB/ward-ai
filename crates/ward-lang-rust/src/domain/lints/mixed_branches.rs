//! An option or an array of one item turned into an iterator in one branch while another branch gives the empty
//! one: `once` and `empty` are two types, so the branches could no longer be one value.
use super::values::tails;
use crate::domain::trees::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The iterator calls of the file whose sibling branch holds the other of the two forms.
pub fn mixed_branches(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    if matches!(node.kind.as_str(), "matchExpression" | "ifExpression") {
        let mut values = Vec::new();
        tails(node, &mut values);
        let calls: Vec<(bool, Span)> = values.into_iter().filter_map(call_of).collect();
        let holds = |empty: bool| calls.iter().any(|(e, _)| *e == empty);
        if holds(true) && holds(false) {
            found.extend(calls.iter().map(|(_, span)| *span));
        }
    }
    node.children.iter().for_each(|c| visit(c, found));
}

/// Whether the value is a call on an option, an array of one item or nothing: whether it is empty, and where.
fn call_of(value: &SyntaxNode) -> Option<(bool, Span)> {
    if value.children.first().is_some_and(|c| c.kind == "'return'") {
        return child(value, "expression").and_then(call_of);
    }
    let written = text(value);
    let receiver = [".iter()", ".iter_mut()", ".into_iter()"].iter().find_map(|call| written.strip_suffix(call))?;
    if receiver == "None" || receiver == "[]" {
        return Some((true, value.span));
    }
    (receiver.starts_with("Some(") || receiver.starts_with('[')).then_some((false, value.span))
}
