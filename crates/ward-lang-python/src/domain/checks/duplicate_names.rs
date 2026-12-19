//! A name defined twice in one class body or listed twice in `__all__`.
use super::batch14::split_arguments;
use super::helpers::{bare_name, binding_targets, of_kinds};
use super::statements::{words, body, block_of};
use super::support::Hit;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

/// A name assigned twice directly in one class body, where the first value is lost.
#[must_use]
pub fn duplicate_class_field_definition(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["classdef"])
        .into_iter()
        .filter_map(|v| block_of(v.node))
        .flat_map(|block| {
            let mut seen = BTreeSet::new();
            body(block)
                .into_iter()
                .filter(|s| s.kind == "expr_stmt")
                .filter_map(|s| match binding_targets(s).as_slice() {
                    [target] => bare_name(target).filter(|n| !seen.insert(n.clone())).map(|_| Hit::at(s.span)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A name listed twice in `__all__`.
#[must_use]
pub fn duplicate_entry_in_dunder_all(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|v| {
            let [target, operator, value] = v.node.children.as_slice() else { return false };
            let listed = words(value);
            bare_name(target).as_deref() == Some("__all__")
                && matches!(text(operator).as_str(), "=" | "+=")
                && matches!(listed.first().map(String::as_str), Some("[" | "("))
                && split_arguments(&listed).is_some_and(|(entries, _)| {
                    let mut seen = BTreeSet::new();
                    entries.iter().filter(|e| e.len() == 1).any(|e| !seen.insert(e[0].clone()))
                })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}
