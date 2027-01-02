//! `collection-expression-preferred`: a variable declared with an explicit array or collection
//! interface type whose initializer is an array creation with its elements (`new[] { 1, 2 }`,
//! `new int[] { 1, 2 }`) or a call of `Array.Empty<T>()` or `Enumerable.Empty<T>()`, named by the
//! type. A collection
//! expression (`[1, 2]`, `[]`) says the same, and the project must compile with C# 12 or later;
//! an unknown language version gives no finding.

use super::library::{core, type_of};
use super::project::{CSHARP_12, lang_major};
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("collection-expression-preferred", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = &["type_", "primary_expression"];

/// The collection types a collection expression converts to, besides arrays.
const TARGETS: [&str; 8] = [
    "System.Collections.Generic.IEnumerable",
    "System.Collections.Generic.IReadOnlyList",
    "System.Collections.Generic.IReadOnlyCollection",
    "System.Collections.Generic.IList",
    "System.Collections.Generic.ICollection",
    "System.Collections.Generic.List",
    "System.Span",
    "System.ReadOnlySpan",
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    if lang_major(types) >= Some(CSHARP_12) {
        declarations(root, types, &mut found);
    }
    found
}

fn declarations(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if let Some((ty, initializers)) = declared_initializers(node) && collection_type(ty, types) {
        found.extend(initializers.into_iter().filter_map(replaceable));
    }
    node.children.iter().for_each(|c| declarations(c, types, found));
}

/// The written type of a local or field declaration and the initializers of what it declares.
pub(super) fn declared_initializers(node: &SyntaxNode) -> Option<(&SyntaxNode, Vec<&SyntaxNode>)> {
    let (ty, declarator, initializer) = match node.kind.as_str() {
        "local_variable_declaration" => (child(node, "local_variable_type").and_then(|t| child(t, "type_"))?, "local_variable_declarator", "local_variable_initializer"),
        "field_declaration" => (child(node, "type_")?, "variable_declarator", "variable_initializer"),
        _ => return None,
    };
    let holders: Vec<&SyntaxNode> = if node.kind == "field_declaration" { children(child(node, "variable_declarators")?, declarator).collect() } else { children(node, declarator).collect() };
    Some((ty, holders.into_iter().filter_map(|d| child(d, initializer)).collect()))
}

/// Whether the written type is a one-dimensional array or one of the collection types.
pub(super) fn collection_type(ty: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(known) = type_of(types, ty) else { return false };
    (known.array_depth == 1 && !text(ty).contains(',')) || (known.array_depth == 0 && TARGETS.contains(&known.name.as_str()))
}

/// The expression of the initializer that a collection expression can replace.
fn replaceable(initializer: &SyntaxNode) -> Option<Span> {
    let value = core(initializer.children.first()?);
    let creates_array = value.kind == "array_creation_expression" && child(value, "array_initializer").is_some() && is_one_dimensional(value);
    (creates_array || is_empty_call(value)).then_some(value.span)
}

/// `Array.Empty<T>()` and `Enumerable.Empty<T>()`, named by the type.
fn is_empty_call(value: &SyntaxNode) -> bool {
    let [callee, open, close] = value.children.as_slice() else { return false };
    let [receiver, dot, name, arguments] = callee.children.as_slice() else { return false };
    text(open) == "(" && text(close) == ")" && text(dot) == "." && text(name) == "Empty" && arguments.kind == "type_argument_list"
        && matches!(text(receiver).as_str(), "Array" | "System.Array" | "Enumerable" | "System.Linq.Enumerable")
}

pub(super) fn is_one_dimensional(creation: &SyntaxNode) -> bool {
    let rank = child(creation, "rank_specifier").or_else(|| child(creation, "type_").and_then(|t| child(t, "rank_specifier")));
    rank.is_some_and(|r| !text(r).contains(',')) && child(creation, "type_").is_none_or(|t| text(t).matches('[').count() == 1)
}
