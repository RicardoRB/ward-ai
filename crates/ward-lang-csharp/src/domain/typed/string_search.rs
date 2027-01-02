//! The two rules on searching a `string`: `string-search-without-comparison` (a `StartsWith`,
//! `EndsWith`, `IndexOf` or `LastIndexOf` of a string literal that leaves the culture to the
//! current one) and `index-of-contains-comparison` (`text.IndexOf(x) >= 0` and its forms, which only
//! ask whether the value occurs). Both read the receiver's type and report only a `string`: a list,
//! an array or a span of bytes has its own ordinal search.
//!
//! One call gives one finding: when the call is the `IndexOf` of a comparison that
//! `index-of-contains-comparison` reports, that rule owns it, because `Contains` also settles the
//! culture, and `string-search-without-comparison` leaves the call out.

use super::library::{MemberCall, as_call, conditional_calls, core, is_type, member_calls, type_of};
use crate::domain::syntax::text;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("string-search-without-comparison", (KINDS, &[FactKind::Type], without_comparison)),
    ("index-of-contains-comparison", (KINDS, &[FactKind::Type], index_of_contains)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "simple_name", "argument_value"];
const STRING: &str = "System.String";
const SEARCHES: [&str; 4] = ["StartsWith", "EndsWith", "IndexOf", "LastIndexOf"];

pub(super) fn without_comparison(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let owned: BTreeSet<Span> = contains_comparisons(root).iter().map(|(_, call)| call.node.span).collect();
    member_calls(root)
        .into_iter()
        .chain(conditional_calls(root))
        .filter(|call| SEARCHES.contains(&call.name.as_str()) && call.args.len() == 1 && is_string_literal(call.args[0]))
        .filter(|call| is_type(type_of(types, call.receiver), STRING) && !owned.contains(&call.node.span))
        .map(|call| call.node.span)
        .collect()
}

pub(super) fn index_of_contains(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    contains_comparisons(root).into_iter().filter(|(_, call)| is_type(type_of(types, call.receiver), STRING)).map(|(comparison, _)| comparison.span).collect()
}

/// A plain or verbatim string literal; a `u8` literal is a span of bytes and a raw string is not read.
fn is_string_literal(node: &SyntaxNode) -> bool {
    let inner = core(node);
    let written = text(inner);
    inner.kind == "literal" && (written.starts_with('"') || written.starts_with("@\"")) && !written.ends_with("u8") && !written.ends_with("U8")
}

/// Every comparison of the tree that asks only whether the one-argument `IndexOf` finds the value,
/// with the call: `>= 0`, `< 0`, `> -1`, `== -1` and `!= -1`.
fn contains_comparisons(root: &SyntaxNode) -> Vec<(&SyntaxNode, MemberCall<'_>)> {
    let mut found = Vec::new();
    collect(root, &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, found: &mut Vec<(&'a SyntaxNode, MemberCall<'a>)>) {
    if let Some(call) = asks_whether_found(node) {
        found.push((node, call));
    }
    node.children.iter().for_each(|c| collect(c, found));
}

fn asks_whether_found(node: &SyntaxNode) -> Option<MemberCall<'_>> {
    let [left, op, right] = node.children.as_slice() else { return None };
    if node.kind != "operator_expression" {
        return None;
    }
    let index_of = |side| as_call(core(side)).filter(|call| call.name == "IndexOf" && call.args.len() == 1);
    let op = text(op);
    // `0 <= x.IndexOf(y)` is `x.IndexOf(y) >= 0` read from the other side.
    let (call, op, limit) = match index_of(left) {
        Some(call) => (call, op.as_str(), text(core(right))),
        None => (index_of(right)?, mirrored(&op), text(core(left))),
    };
    let fits = match op {
        ">=" | "<" => limit == "0",
        ">" | "==" | "!=" => limit == "-1",
        _ => false,
    };
    fits.then_some(call)
}

fn mirrored(op: &str) -> &str {
    match op {
        "<=" => ">=",
        ">=" => "<=",
        "<" => ">",
        ">" => "<",
        same => same,
    }
}
