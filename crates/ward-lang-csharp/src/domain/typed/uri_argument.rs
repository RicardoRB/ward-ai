//! `uri-argument-passed-as-string`: a call of an `HttpClient` request method that is given the address
//! as a `string` where the same method has an overload that takes a `Uri`. A string is parsed and
//! escaped again at the call, so a malformed address fails late; a `Uri` is checked once, where it is built.

use super::library::{FACT_KINDS, is_type, member_calls, type_of};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("uri-argument-passed-as-string", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const CLIENT: &str = "System.Net.Http.HttpClient";
/// The methods of `HttpClient` that have both a `string` and a `Uri` overload for the address.
const METHODS: [&str; 8] = ["GetAsync", "GetStringAsync", "GetByteArrayAsync", "GetStreamAsync", "DeleteAsync", "PostAsync", "PutAsync", "PatchAsync"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    member_calls(root)
        .into_iter()
        .filter(|c| METHODS.contains(&c.name.as_str()))
        .filter(|c| is_type(type_of(types, c.receiver), CLIENT) && c.args.first().is_some_and(|address| is_type(type_of(types, address), "System.String")))
        .map(|c| c.node.span)
        .collect()
}
