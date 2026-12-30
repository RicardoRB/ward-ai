//! `if x in s: s.remove(x)`, which `s.discard(x)` says at once when `s` is a set. A list has no
//! `discard`, so the receiver must be proven a set.
use super::containers::{Held, held};
use super::helpers::{of_kinds, unwrap_any};
use super::name_table::NameTable;
use super::statement_readers::{MethodCall, core, method_call, receiver_text, sole_statement};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, text};

/// The `if` statement without `else` whose test and only statement name one set and one item.
#[must_use]
pub fn check_and_remove_from_set(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let candidates: Vec<(Visit<'_>, MethodCall<'_>)> = of_kinds(root, &["if_stmt"])
        .into_iter()
        .filter_map(|visit| removal_after_test(visit.node).map(|call| (visit, call)))
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let table = NameTable::of(root);
    candidates
        .into_iter()
        .filter(|(visit, call)| held(&table, &visit.ancestors, &call.receiver) == Held::Set)
        .map(|(visit, _)| Hit::at(visit.node.span))
        .collect()
}

/// The `remove` call of an `if x in s: s.remove(x)`, whatever `s` holds.
fn removal_after_test(node: &SyntaxNode) -> Option<MethodCall<'_>> {
    let [_, test, _, body] = node.children.as_slice() else {
        return None;
    };
    let [item, operator, collection] = unwrap_any(test).children.as_slice() else {
        return None;
    };
    let call = sole_statement(body).and_then(|only| method_call(core(only)))?;
    let [argument] = call.arguments.as_slice() else {
        return None;
    };
    let same = text(operator) == "in"
        && call.method == "remove"
        && text(argument) == text(item)
        && receiver_text(&call) == text(collection);
    same.then_some(call)
}
