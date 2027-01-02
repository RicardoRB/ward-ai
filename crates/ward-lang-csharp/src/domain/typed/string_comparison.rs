//! `string-comparison-kind`: a call of a `string` comparison that does not say how to compare.
//! Either the call has an overload that takes a `StringComparison` and leaves it out (`Equals`,
//! `Compare`, `StartsWith`, `EndsWith`, `IndexOf`, `LastIndexOf`, and from .NET 5 `Contains` and
//! `Replace`), or an equality or ordering call names an invariant-culture `StringComparison`,
//! which no text a program shows to people needs for a comparison it makes itself.

use super::framework::targets_net;
use super::library::{FACT_KINDS, MemberCall, call_of, core, is_type, member_calls, type_of};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("string-comparison-kind", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

/// The fewest arguments of a static `string.Compare` with a comparison: two strings and the comparison.
const STATIC_COMPARE_ARGS: usize = 3;

pub(super) const KINDS: &[&str] = FACT_KINDS;
const STRING: &str = "System.String";
const INT: &str = "System.Int32";
/// A call that has a `StringComparison` overload: the method, its parameter types, and whether the overload needs .NET 5.
const WITHOUT: [(&str, &[&str], bool); 13] = [
    ("StartsWith", &[STRING], false),
    ("EndsWith", &[STRING], false),
    ("IndexOf", &[STRING], false),
    ("IndexOf", &[STRING, INT], false),
    ("IndexOf", &[STRING, INT, INT], false),
    ("LastIndexOf", &[STRING], false),
    ("LastIndexOf", &[STRING, INT], false),
    ("LastIndexOf", &[STRING, INT, INT], false),
    ("Equals", &[STRING], false),
    ("Equals", &[STRING, STRING], false),
    ("Compare", &[STRING, STRING], false),
    ("Contains", &[STRING], true),
    ("Replace", &[STRING, STRING], true),
];
const FROM: u32 = 5;
const INVARIANT: [&str; 2] = ["InvariantCulture", "InvariantCultureIgnoreCase"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let from_five = targets_net(types, FROM);
    member_calls(root)
        .into_iter()
        .filter(|c| invariant_comparison(c, types) || call_of(types, c.node, STRING).is_some_and(|target| omits_comparison(target, from_five)))
        .map(|c| c.node.span)
        .collect()
}

fn omits_comparison(target: &CallTarget, from_five: bool) -> bool {
    WITHOUT.iter().any(|(name, parameters, needs_five)| {
        target.name == *name && (from_five || !needs_five) && target.parameters.len() == parameters.len() && target.parameters.iter().zip(*parameters).all(|(p, want)| p.name == *want && p.array_depth == 0)
    })
}

/// `Equals` or `Compare` on a string whose last argument is `StringComparison.InvariantCulture` or its
/// ignore-case form. The enum is not in the library table, so the written name decides.
fn invariant_comparison(call: &MemberCall<'_>, types: &UnitTypeFacts) -> bool {
    let Some(last) = call.args.last() else { return false };
    let named = text(core(last));
    let static_call = matches!(text(call.receiver).as_str(), "string" | "String" | "System.String") && call.args.len() >= STATIC_COMPARE_ARGS && call.args[..2].iter().all(|a| is_type(type_of(types, a), STRING));
    let on_string = static_call || is_type(type_of(types, call.receiver), STRING);
    matches!(call.name.as_str(), "Equals" | "Compare") && call.args.len() >= 2 && on_string && INVARIANT.iter().any(|v| named == format!("StringComparison.{v}") || named == format!("System.StringComparison.{v}"))
}
