//! `contains-call-redundant-for-sets`: `if (!set.Contains(x)) set.Add(x);` and
//! `if (set.Contains(x)) set.Remove(x);` on a set, where `Add` and `Remove` already test for the
//! item and tell the result. The receiver must be a known set, the item a value that reads the
//! same twice, and the `if` must have no `else`.

use super::library::{FACT_KINDS, as_call, is_type, negated, plain_if, sole_expression, stable_key, type_of};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("contains-call-redundant-for-sets", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const SETS: [&str; 2] = ["System.Collections.Generic.ISet", "System.Collections.Generic.HashSet"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    found.extend(guarded_update(node, types));
    node.children.iter().for_each(|c| visit(c, types, found));
}

/// An `if` whose test is a `Contains` and whose only statement is the `Add` or `Remove` of the same item.
fn guarded_update(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<Span> {
    let (condition, branch) = plain_if(node)?;
    let (test, update) = match negated(condition) {
        Some(inner) => (inner, "Add"),
        None => (condition, "Remove"),
    };
    let (Some(contains), Some(body)) = (as_call(test), sole_expression(branch).and_then(as_call)) else { return None };
    let redundant = contains.name == "Contains"
        && body.name == update
        && contains.args.len() == 1
        && body.args.len() == 1
        && SETS.iter().any(|set| is_type(type_of(types, contains.receiver), set))
        && text(contains.receiver) == text(body.receiver)
        && stable_key(contains.args[0])
        && text(contains.args[0]) == text(body.args[0]);
    redundant.then_some(contains.node.span)
}
