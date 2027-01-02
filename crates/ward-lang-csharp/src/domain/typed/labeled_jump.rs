//! `labeled-jump-statement`: a `goto` out of a nested loop that a labeled `break` or `continue`
//! replaces, as C# 15 writes them. Two shapes: the label is the statement right after the outer
//! loop (`break`), or it is an empty statement ending the body of the outer loop (`continue`).
//! The `goto` must sit in a loop inside the outer one, and nothing else may jump to the label.
//! The flag variable that is tested at each level is not decided. The project must compile with
//! C# 15 or later; an unknown version gives no finding.

use super::project::{CSHARP_15, lang_major};
use crate::domain::modern::statement;
use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("labeled-jump-statement", (KINDS, &[FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["iteration_statement"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    if lang_major(types) >= Some(CSHARP_15) {
        visit(root, &mut found);
    }
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    if node.kind == "statement_list" {
        break_label(node, found);
    }
    if node.kind == "iteration_statement" {
        continue_label(node, found);
    }
    node.children.iter().for_each(|c| visit(c, found));
}

/// `for (...) { for (...) { goto done; } }` followed by `done: ...`.
fn break_label(list: &SyntaxNode, found: &mut Vec<Span>) {
    let statements: Vec<&SyntaxNode> = list.children.iter().map(statement).collect();
    for pair in statements.windows(2) {
        let [outer, next] = pair else { continue };
        if outer.kind == "iteration_statement" && next.kind == "labeled_statement" {
            only_nested_jumps(outer, list, &label(next), found);
        }
    }
}

/// `for (...) { for (...) { goto next; } next: ; }`.
fn continue_label(outer: &SyntaxNode, found: &mut Vec<Span>) {
    let Some(list) = last_list(outer) else { return };
    let Some(last) = list.children.last().map(statement).filter(|s| s.kind == "labeled_statement") else { return };
    if child(last, "statement").map(statement).is_some_and(|s| s.kind == "empty_statement") {
        only_nested_jumps(outer, outer, &label(last), found);
    }
}

fn last_list(outer: &SyntaxNode) -> Option<&SyntaxNode> {
    let [loop_statement] = outer.children.as_slice() else { return None };
    let block = statement(loop_statement.children.last()?);
    child(block, "statement_list")
}

fn label(labeled: &SyntaxNode) -> String {
    child(labeled, "identifier").map(text).unwrap_or_default()
}

/// Reports the jumps to `label` inside `outer` when each of them is in a loop within a loop, and
/// every jump to it in `whole` is one of them.
fn only_nested_jumps(outer: &SyntaxNode, whole: &SyntaxNode, label: &str, found: &mut Vec<Span>) {
    let (mut deep, mut inside, mut everywhere) = (Vec::new(), 0, 0);
    jumps(outer, label, 0, &mut deep, &mut inside);
    jumps(whole, label, 0, &mut Vec::new(), &mut everywhere);
    if !deep.is_empty() && inside == deep.len() && everywhere == deep.len() {
        found.extend(deep);
    }
}

/// The jumps to `label` under `node` that sit in two nested loops, and the number of all of them.
fn jumps(node: &SyntaxNode, label: &str, loops: usize, deep: &mut Vec<Span>, total: &mut usize) {
    let loops = loops + usize::from(node.kind == "iteration_statement");
    if node.kind == "goto_statement" && matches!(node.children.as_slice(), [_, target, _] if target.kind == "identifier" && text(target) == label) {
        *total += 1;
        if loops >= 2 {
            deep.push(node.span);
        }
    }
    node.children.iter().for_each(|c| jumps(c, label, loops, deep, total));
}
