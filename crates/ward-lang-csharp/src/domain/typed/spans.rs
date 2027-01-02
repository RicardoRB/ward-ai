//! The rules on `Span<T>`: a span compared to `null` or `default` (`span-compared-to-null`), and
//! `Fill` with zero (`span-clear-instead-of-fill`). The operand or receiver must be a known span.

use super::library::{FACT_KINDS, core, member_calls, type_of};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("span-compared-to-null", (KINDS, &[FactKind::Type], compared_to_null)),
    ("span-clear-instead-of-fill", (KINDS, &[FactKind::Type], fill_with_zero)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const SPANS: [&str; 2] = ["System.Span", "System.ReadOnlySpan"];
const NUMBERS: [&str; 10] = ["Byte", "SByte", "Int16", "UInt16", "Int32", "UInt32", "Int64", "UInt64", "Single", "Double"];

pub(super) fn compared_to_null(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    comparisons(root, types, &mut found);
    found
}

fn comparisons(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if let [left, op, right] = node.children.as_slice() && matches!(text(op).as_str(), "==" | "!=") {
        let empty = |n: &SyntaxNode| matches!(text(core(n)).as_str(), "null" | "default");
        let span = |n: &SyntaxNode| type_of(types, n).is_some_and(|t| SPANS.contains(&t.name.as_str()) && t.array_depth == 0);
        if (empty(right) && span(left)) || (empty(left) && span(right)) {
            found.push(node.span);
        }
    }
    node.children.iter().for_each(|c| comparisons(c, types, found));
}

pub(super) fn fill_with_zero(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    member_calls(root)
        .into_iter()
        .filter(|c| c.name == "Fill" && c.args.len() == 1 && matches!(text(core(c.args[0])).as_str(), "0" | "default"))
        .filter(|c| type_of(types, c.receiver).is_some_and(|t| t.name == "System.Span" && t.array_depth == 0 && t.arguments.len() == 1 && NUMBERS.iter().any(|n| t.arguments[0].name == format!("System.{n}"))))
        .map(|c| c.node.span)
        .collect()
}
