//! A `try` in a loop whose handlers all leave the loop body for good, so the `try` can stand
//! around the loop. A handler that lets the loop go on has to stay inside it.
use super::helpers::of_kinds;
use super::support::Hit;
use crate::domain::syntax::{leaves, text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// The statements that end a handler and the loop around it.
const LEAVING: [&str; 3] = ["break_stmt", "return_stmt", "raise_stmt"];

/// A `try` with handlers, in a loop of the same function, where every handler leaves.
pub fn try_except_in_loop(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["try_stmt"])
        .into_iter()
        .filter(|visit| in_loop(&visit.ancestors) && every_handler_leaves(visit.node))
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn in_loop(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rev()
        .take_while(|a| !matches!(a.kind.as_str(), "funcdef" | "classdef"))
        .any(|a| matches!(a.kind.as_str(), "for_stmt" | "while_stmt"))
}

/// Whether the statement has a handler and each one ends in `break`, `return` or `raise`.
fn every_handler_leaves(attempt: &SyntaxNode) -> bool {
    let parts = &attempt.children;
    let mut handlers = parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.kind == "except_clause" || text(part) == "except")
        .filter_map(|(at, _)| parts.get(at + 2))
        .peekable();
    handlers.peek().is_some() && handlers.all(leaves_loop)
}

/// Whether no path through the block reaches its end.
fn leaves_loop(block: &SyntaxNode) -> bool {
    leaves(block).last().is_some_and(|last| statement_leaves(last))
}

fn statement_leaves(statement: &SyntaxNode) -> bool {
    match statement.kind.as_str() {
        "if_stmt" => all_branches_leave(statement),
        "with_stmt" => statement.children.last().is_some_and(leaves_loop),
        kind => LEAVING.contains(&kind),
    }
}

/// Whether an `if` has an `else` and each of its blocks leaves.
fn all_branches_leave(statement: &SyntaxNode) -> bool {
    let parts = &statement.children;
    let has_else = parts.iter().any(|part| text(part) == "else");
    has_else && parts.iter().enumerate().filter(|(_, part)| text(part) == ":").all(|(at, _)| parts.get(at + 1).is_some_and(leaves_loop))
}
