//! Checks of `yield` in loops and constructors, and of `while 1`.
use super::bodies::own_scope;
use super::helpers::{of_kinds, spells};
use super::statements::{words, body, block_of, has_token};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::Visit;

fn in_async_function(visit: &Visit<'_>) -> bool {
    visit
        .ancestors
        .iter()
        .rposition(|a| a.kind == "funcdef")
        .is_some_and(|at| at > 0 && visit.ancestors[at - 1].kind == "async_stmt")
}

/// A `for` loop whose only statement yields the loop name, which `yield from` writes.
#[must_use]
pub fn yield_in_for_loop(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["for_stmt"])
        .into_iter()
        .filter(|v| {
            let [_, target, ..] = v.node.children.as_slice() else { return false };
            let name = words(target);
            v.parent().is_none_or(|p| p.kind != "async_stmt")
                && !has_token(v.node, "else")
                && !in_async_function(v)
                && name.len() == 1
                && block_of(v.node).is_some_and(|b| {
                    matches!(body(b).as_slice(), [only] if only.kind == "yield_stmt" && words(only) == ["yield", name[0].as_str()])
                })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// A `yield` in `__init__`, which makes the constructor a generator that returns an object.
#[must_use]
pub fn yield_in_init(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| {
            v.node.children.iter().any(|c| c.kind == "name" && spells(c, "__init__"))
                && v.ancestors.iter().rev().find(|a| matches!(a.kind.as_str(), "funcdef" | "classdef")).is_some_and(|a| a.kind == "classdef")
        })
        .flat_map(|v| own_scope(v.node, &["yield_expr"]).into_iter().map(|y| Hit::at(y.span)).collect::<Vec<_>>())
        .collect()
}

/// `while 1:`, which `while True:` states.
#[must_use]
pub fn while_one(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["while_stmt"])
        .into_iter()
        .filter(|v| v.node.children.get(1).is_some_and(|c| words(c) == ["1"]))
        .map(|v| Hit::at(v.node.span))
        .collect()
}
