//! `search-values-not-cached`: `IndexOfAny`, `ContainsAny` and their `Except` and `LastIndexOf`
//! forms called on a span with a constant set of more than five values (a string literal, an
//! array written in place, or a field that holds one), which a cached `SearchValues` instance
//! searches faster. `SearchValues` exists from .NET 8, so every target must have it.

use super::body_locals::scopes_of;
use super::framework::targets_net;
use super::library::{FACT_KINDS, core, member_calls, string_literal, type_of};
use super::tree::type_declarations;
use crate::domain::syntax::{child, children, name};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::UnitScopes;
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("search-values-not-cached", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const FROM: u32 = 8;
/// The calls whose last argument is the set of values.
const CALLS: [&str; 6] = ["IndexOfAny", "IndexOfAnyExcept", "LastIndexOfAny", "LastIndexOfAnyExcept", "ContainsAny", "ContainsAnyExcept"];
const SPANS: [&str; 2] = ["System.Span", "System.ReadOnlySpan"];
/// The rule reports sets that are larger than this; a smaller one has an optimal path already.
const UNCACHED_UP_TO: usize = 5;

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    if !targets_net(types, FROM) {
        return Vec::new();
    }
    let scopes = scopes_of(root);
    member_calls(root)
        .into_iter()
        .filter(|c| CALLS.contains(&c.name.as_str()) && type_of(types, c.receiver).is_some_and(|t| t.array_depth == 0 && SPANS.contains(&t.name.as_str())))
        .filter(|c| c.args.last().is_some_and(|values| size(values, root, &scopes).is_some_and(|n| n > UNCACHED_UP_TO)))
        .map(|c| c.node.span)
        .collect()
}

/// How many constant values the argument holds, when it is a literal, an array written in place or
/// a name that the scope analysis resolves to a field with such an array.
fn size(argument: &SyntaxNode, root: &SyntaxNode, scopes: &UnitScopes) -> Option<usize> {
    let value = core(argument);
    if let Some(literal) = string_literal(value) {
        return Some(literal.chars().count());
    }
    if value.kind == "simple_name" {
        return field_initializer(value, root, scopes).and_then(constants);
    }
    constants(value)
}

/// The elements of an array whose items are all literals.
fn constants(node: &SyntaxNode) -> Option<usize> {
    let initializer = if node.kind == "array_initializer" { node } else { child(node, "array_initializer")? };
    let items: Vec<&SyntaxNode> = child(initializer, "variable_initializer_list").map(|list| children(list, "variable_initializer").collect())?;
    items.iter().all(|item| item.children.first().is_some_and(|value| core(value).kind == "literal")).then_some(items.len())
}

/// The initializer of the field that the name `reference` resolves to in this file.
fn field_initializer<'a>(reference: &SyntaxNode, root: &'a SyntaxNode, scopes: &UnitScopes) -> Option<&'a SyntaxNode> {
    let ident = name(reference)?;
    let declaration = scopes.references().iter().find(|r| r.span.start_offset() == ident.span.start_offset())?.resolved.as_ref()?.declaration.start_offset();
    type_declarations(root).into_iter().flat_map(|d| d.members).filter(|m| m.mods.contains("static") && m.mods.contains("readonly")).filter_map(|m| child(m.body, "variable_declarators")).flat_map(|list| children(list, "variable_declarator")).find(|d| name(d).is_some_and(|n| n.span.start_offset() == declaration)).and_then(|d| child(d, "variable_initializer")).and_then(|init| init.children.first()).map(core)
}
