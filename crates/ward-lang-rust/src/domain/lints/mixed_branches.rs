//! An option or an array of one item turned into an iterator in one branch while another branch gives the empty
//! one: `once` and `empty` are two types, so the branches could no longer be one value.
use crate::domain::trees::{all, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The iterator calls of the file whose sibling branch holds the other of the two forms.
pub fn mixed_branches(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    let branches: Vec<&SyntaxNode> = match node.kind.as_str() {
        "matchExpression" => all(node, "matchArms")
            .first()
            .map(|arms| arms.children.iter().filter(|c| c.kind.starts_with("matchArm") && c.kind != "matchArm").chain(arms.children.iter().filter(|c| c.kind == "expression")).collect())
            .unwrap_or_default(),
        "ifExpression" => node.children.iter().filter(|c| matches!(c.kind.as_str(), "blockExpression" | "ifExpression")).collect(),
        _ => Vec::new(),
    };
    let calls: Vec<Vec<(bool, Span)>> = branches.iter().map(|branch| calls_of(branch)).collect();
    let holds = |empty: bool| calls.iter().flatten().any(|(e, _)| *e == empty);
    if holds(true) && holds(false) {
        found.extend(calls.iter().flatten().map(|(_, span)| *span));
    }
    node.children.iter().for_each(|c| visit(c, found));
}

/// The calls of a branch on an option, an array of one item or nothing: whether each is empty, and where.
fn calls_of(branch: &SyntaxNode) -> Vec<(bool, Span)> {
    let mut found = Vec::new();
    collect(branch, &mut found);
    found
}

fn collect(node: &SyntaxNode, found: &mut Vec<(bool, Span)>) {
    if node.kind == "expression" {
        let written = text(node);
        let receiver = [".iter()", ".iter_mut()", ".into_iter()"]
            .iter()
            .find_map(|call| written.strip_suffix(call));
        if let Some(receiver) = receiver {
            if receiver == "None" || receiver == "[]" {
                found.push((true, node.span));
                return;
            }
            if receiver.starts_with("Some(") || receiver.starts_with('[') {
                found.push((false, node.span));
                return;
            }
        }
    }
    node.children.iter().for_each(|c| collect(c, found));
}
