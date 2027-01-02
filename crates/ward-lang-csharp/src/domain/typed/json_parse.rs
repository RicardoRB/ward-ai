//! `json-element-parse-preferred`: `JsonDocument.Parse(text).RootElement`, where `JsonElement.Parse`
//! gives the element without a document to dispose. `JsonElement.Parse` is new in .NET 10, so
//! the rule reports only where every target framework is .NET 10 or later. The call is read from
//! its text and the type of its argument: past .NET 8 the library table settles no overload.

use super::framework::targets_net;
use super::library::{FACT_KINDS, as_call, core, is_type, type_of};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("json-element-parse-preferred", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const DOCUMENT: &str = "System.Text.Json.JsonDocument";
/// `JsonElement.Parse` exists from this release of .NET on.
const FROM: u32 = 10;

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    if targets_net(types, FROM) {
        visit(root, types, &mut found);
    }
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if root_of_parse(node, types) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

/// `JsonDocument.Parse(string).RootElement`: the overload over a string is the one `JsonElement.Parse` repeats.
fn root_of_parse(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let [parsed, dot, name] = node.children.as_slice() else { return false };
    node.kind == "primary_expression"
        && text(dot) == "."
        && text(name) == "RootElement"
        && as_call(core(parsed)).is_some_and(|c| c.name == "Parse" && matches!(text(c.receiver).as_str(), "JsonDocument" | DOCUMENT) && c.args.first().is_some_and(|a| is_type(type_of(types, a), "System.String")))
}
