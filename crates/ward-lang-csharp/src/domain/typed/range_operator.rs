//! `range-operator-preferred`: `Substring` on a `string`, or `Slice` on a `Span` or
//! `ReadOnlySpan`, with the one or two arguments that a range expresses (`s[start..]`,
//! `s[start..(start + length)]`). The project must compile with C# 8 or later and every framework it
//! targets must have `System.Range`; an unknown language version or target gives no finding.

use super::library::{FACT_KINDS, member_calls, type_of};
use super::project::{CSHARP_8, core3_or_later, lang_major};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("range-operator-preferred", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    if lang_major(types) < Some(CSHARP_8) || !core3_or_later(types) {
        return Vec::new();
    }
    member_calls(root)
        .into_iter()
        .filter(|c| (1..=2).contains(&c.args.len()))
        .filter(|c| {
            let ty = type_of(types, c.receiver).filter(|t| t.array_depth == 0);
            match c.name.as_str() {
                "Substring" => ty.is_some_and(|t| t.name == "System.String"),
                "Slice" => ty.is_some_and(|t| matches!(t.name.as_str(), "System.Span" | "System.ReadOnlySpan")),
                _ => false,
            }
        })
        .map(|c| c.node.span)
        .collect()
}
