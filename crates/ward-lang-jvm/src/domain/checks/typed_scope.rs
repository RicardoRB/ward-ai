//! Typed checks over the calls and annotations inside members.
use super::members::{CONSTRUCTOR, MEMBER, METHOD, declaration_of};
use super::support::{TypedFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::types::{CallTarget, FactKind};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::FactNeed;

/// What `repeated-call-argument` reads.
#[must_use]
pub fn repeated_need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call])
}

/// Reports a method or constructor that calls one of `names` of `declaring_types` twice with the
/// same first argument variable.
///
/// # Panics
/// Panics when the names make an invalid pattern.
pub fn repeated_call_argument(
    declaring_types: BTreeSet<String>,
    names: &BTreeSet<String>,
) -> TypedFind {
    let call = JavaRegex::new(&format!(
        "^(?:[\\w.]+\\.)?(?:{})\\((\\w+)[,)]",
        names.iter().cloned().collect::<Vec<_>>().join("|")
    ))
    .unwrap_or_else(|error| panic!("invalid pattern: {error}"));
    Box::new(move |root, types| {
        visits(root, &|kind| kind == METHOD || kind == CONSTRUCTOR)
            .into_iter()
            .filter(|visit| {
                let mut seen = BTreeSet::new();
                all_descendants(visit.node).into_iter().any(|node| {
                    node.kind == "expression"
                        && call.captures(&text(node)).is_some_and(|found| {
                            types
                                .call_target(&node.span)
                                .is_some_and(|target| declares(&declaring_types, target))
                                && !seen.insert(found.text(1).to_owned())
                        })
                })
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn declares(declaring_types: &BTreeSet<String>, target: &CallTarget) -> bool {
    target
        .declaring_type
        .as_ref()
        .is_some_and(|ty| declaring_types.contains(&ty.name))
}

/// What `method-outside-scope` reads.
#[must_use]
pub fn scope_need() -> FactNeed {
    FactNeed::of(&[MEMBER], &[FactKind::Annotations])
}

/// Reports a method with one of `annotations` that sits in none of the nullness `scopes`.
pub fn method_outside_scope(annotations: BTreeSet<String>, scopes: BTreeSet<String>) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == MEMBER)
            .into_iter()
            .filter(|visit| {
                let facts = types.at(&visit.node.span);
                declaration_of(visit.node).kind == METHOD
                    && facts.annotations.iter().any(|a| annotations.contains(a))
                    && !facts.scopes.iter().any(|s| scopes.contains(s))
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}
