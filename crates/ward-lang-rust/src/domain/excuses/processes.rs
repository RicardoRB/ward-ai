//! The children that are reaped, or never made, though the function does not wait on the binding.
use super::{Place, at_places, attributes, place};
use crate::domain::trees::{child, find, leaves, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;

/// A child that is killed with an awaited `kill`, which waits for it, and a `spawn` that ends a test which has to
/// panic there.
pub fn zombie_processes(root: &SyntaxNode, matched: &BTreeSet<Place>, _: &UnitTypeFacts) -> BTreeSet<Place> {
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let Some(at) = above.iter().rposition(|one| one.kind == "function_") else { return };
        if killed(node, above[at]) || panics_there(node, &above[..=at]) {
            excused.insert(place(node));
        }
    });
    excused
}

/// Whether the function awaits `kill` of the child that `node` binds: the `kill` of an asynchronous child also
/// waits, and the one of the standard library is not awaited.
fn killed(node: &SyntaxNode, function: &SyntaxNode) -> bool {
    let bound = child(node, "patternNoTopAlt").and_then(|pattern| find(pattern, "identifier")).map(name);
    let Some(bound) = bound else { return false };
    let mut all = Vec::new();
    leaves(function, &mut all);
    let tokens: Vec<String> = all.into_iter().map(text).collect();
    tokens.windows(7).any(|window| {
        window[0] == bound && window[1..].iter().map(String::as_str).eq([".", "kill", "(", ")", ".", "await"])
    })
}

/// Whether `node` is in the last statement of a `should_panic` test: the test fails when that statement returns.
fn panics_there(node: &SyntaxNode, above: &[&SyntaxNode]) -> bool {
    let tested = above.iter().rev().take(3).flat_map(|one| attributes(one)).any(|one| one == "should_panic");
    let last = above
        .last()
        .and_then(|function| child(function, "blockExpression"))
        .and_then(|body| child(body, "statements"))
        .and_then(|statements| statements.children.iter().next_back());
    tested && last.is_some_and(|last| last.span.start_offset() <= node.span.start_offset() && node.span.end_offset() <= last.span.end_offset())
}
