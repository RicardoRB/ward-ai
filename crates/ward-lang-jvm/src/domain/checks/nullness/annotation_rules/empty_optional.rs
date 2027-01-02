//! The rule about `get` on an optional that is known to be empty.
use super::flow::call;
use super::optional_receivers;
use super::syntax;
use super::{Unit, hit};
use crate::domain::checks::finder_checks::Hit;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The index of the then-statement among the children of an if statement.
const THEN: usize = 4;

/// A `get` on an optional that is known to be empty.
pub(super) fn get_on_empty_optional(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for visit in visits(unit.root, &|kind| kind == "expression") {
        if let Some(found) = call(visit.node)
            && found.name == "get"
            && found.args.is_empty()
            && found.receiver == "Optional.empty()"
        {
            hits.push(hit(visit.node, found.receiver));
        }
    }
    let optionals = optional_receivers::names(unit.root);
    for visit in visits(unit.root, &|kind| kind == "statement") {
        guarded(visit.node, &optionals, &mut hits);
    }
    hits
}

/// The `get` calls in the then-branch of `if (!x.isPresent())` or `x.isEmpty()`.
fn guarded(statement: &SyntaxNode, optionals: &BTreeSet<String>, hits: &mut Vec<Hit>) {
    let parts = &statement.children;
    if parts.len() <= THEN || text(&parts[0]) != "if" {
        return;
    }
    let condition = text(&parts[2]);
    let Some(name) = absent_name(&condition).filter(|name| optionals.contains(*name)) else {
        return;
    };
    for expression in syntax::expressions(Some(&parts[THEN])) {
        if let Some(found) = call(expression)
            && found.name == "get"
            && found.args.is_empty()
            && found.receiver == name
            && !optional_receivers::reassigned_before(&parts[THEN], name, expression)
        {
            hits.push(hit(expression, name));
        }
    }
}

/// The variable of `!x.isPresent()` or `x.isEmpty()`, when the condition is exactly that.
fn absent_name(condition: &str) -> Option<&str> {
    let name = match condition.strip_prefix('!') {
        Some(rest) => rest.strip_suffix(".isPresent()")?,
        None => condition.strip_suffix(".isEmpty()")?,
    };
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some(name)
}
