//! The rules on collections and LINQ calls: a LINQ call a property answers (`linq-call-replaceable-by-property`),
//! an immutable collection converted again (`immutable-collection-converted-again`), `AsParallel`
//! as the source of a `foreach` (`as-parallel-in-foreach`), and a `ContainsKey` test followed by
//! a read of the same key (`dictionary-try-get-value-preferred`). The receiver must be a known
//! library collection.

use super::library::{FACT_KINDS, MemberCall, as_call, core, is_type, member_calls, stable_key, type_of};
use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("linq-call-replaceable-by-property", (KINDS, &[FactKind::Type], property_instead_of_linq)),
    ("immutable-collection-converted-again", (KINDS, &[FactKind::Type], immutable_converted_again)),
    ("as-parallel-in-foreach", (KINDS, &[FactKind::Type], as_parallel_in_foreach)),
    ("dictionary-try-get-value-preferred", (KINDS, &[FactKind::Type], contains_key_then_read)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
/// The collections of `System.Collections.Generic` that have a `Count` property.
const GENERIC_WITH_COUNT: [&str; 17] = [
    "List", "HashSet", "Queue", "Stack", "LinkedList", "SortedSet", "ICollection", "IList", "IReadOnlyCollection", "IReadOnlyList", "ISet", "IReadOnlySet", "IDictionary", "IReadOnlyDictionary", "SortedDictionary", "SortedList", "Dictionary",
];
/// The collections that have a `Count` property or, for the array, a `Length`, and the immutable array.
const OTHER_WITH_SIZE: [&str; 5] = ["System.Collections.Concurrent.ConcurrentDictionary", "System.Collections.Immutable.ImmutableArray", "System.Collections.Immutable.ImmutableDictionary", "System.Collections.Immutable.ImmutableHashSet", "System.Collections.Immutable.ImmutableList"];
/// The collections that have an `IsEmpty` property.
const WITH_IS_EMPTY: [&str; 5] = OTHER_WITH_SIZE;
const DICTIONARIES: [&str; 5] = ["IDictionary", "IReadOnlyDictionary", "SortedDictionary", "SortedList", "Dictionary"];

fn is_generic(ty: &TypeRef, namespace: &str, names: &[&str]) -> bool {
    ty.array_depth == 0 && names.iter().any(|n| ty.name == format!("{namespace}.{n}"))
}

/// Whether the type is an array or a collection that has a `Length` or `Count` property.
fn has_size_member(ty: &TypeRef) -> bool {
    ty.array_depth > 0 || is_generic(ty, "System.Collections.Generic", &GENERIC_WITH_COUNT) || OTHER_WITH_SIZE.contains(&ty.name.as_str())
}

fn indexed(ty: &TypeRef) -> bool {
    ty.array_depth > 0 || is_generic(ty, "System.Collections.Generic", &["List", "IList", "IReadOnlyList"])
}

pub(super) fn property_instead_of_linq(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found: Vec<Span> = member_calls(root).into_iter().filter(|c| replaceable(c, types)).map(|c| c.node.span).collect();
    comparisons(root, types, &mut found);
    found
}

fn replaceable(call: &MemberCall<'_>, types: &UnitTypeFacts) -> bool {
    let Some(ty) = type_of(types, call.receiver).filter(|_| call.args.is_empty()) else { return false };
    match call.name.as_str() {
        "Count" | "Any" => has_size_member(ty),
        "First" | "Last" => indexed(ty),
        _ => false,
    }
}

fn is_empty_property(ty: &TypeRef) -> bool {
    ty.array_depth == 0 && WITH_IS_EMPTY.contains(&ty.name.as_str())
}

/// A `Count` or `Length` property of a collection with `IsEmpty` compared with zero.
fn comparisons(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if let [left, op, right] = node.children.as_slice()
        && matches!(text(op).as_str(), "==" | "!=" | ">")
        && text(core(right)) == "0"
        && property_receiver(core(left)).is_some_and(|receiver| type_of(types, receiver).is_some_and(is_empty_property))
    {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| comparisons(c, types, found));
}

/// The receiver of `receiver.Count` or `receiver.Length`.
fn property_receiver(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.children.as_slice() {
        [receiver, dot, name] if node.kind == "primary_expression" && text(dot) == "." && matches!(text(name).as_str(), "Count" | "Length") => Some(receiver),
        _ => None,
    }
}

const IMMUTABLE_CONVERSIONS: [(&str, &str); 5] = [
    ("ToImmutableArray", "ImmutableArray"),
    ("ToImmutableList", "ImmutableList"),
    ("ToImmutableHashSet", "ImmutableHashSet"),
    ("ToImmutableSortedSet", "ImmutableSortedSet"),
    ("ToImmutableDictionary", "ImmutableDictionary"),
];

pub(super) fn immutable_converted_again(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    member_calls(root)
        .into_iter()
        .filter(|c| c.args.is_empty())
        .filter(|c| IMMUTABLE_CONVERSIONS.iter().any(|(method, ty)| c.name == *method && is_type(type_of(types, c.receiver), &format!("System.Collections.Immutable.{ty}"))))
        .map(|c| c.node.span)
        .collect()
}

pub(super) fn as_parallel_in_foreach(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    foreach_sources(root, types, &mut found);
    found
}

fn foreach_sources(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "foreach_statement"
        && let Some(source) = node.children.iter().skip_while(|c| text(c) != "in").nth(1)
        && let Some(call) = as_call(core(source)).filter(|c| c.name == "AsParallel" && c.args.is_empty())
        && type_of(types, call.receiver).is_some_and(|t| t.name.starts_with("System."))
    {
        found.push(call.node.span);
    }
    node.children.iter().for_each(|c| foreach_sources(c, types, found));
}

pub(super) fn contains_key_then_read(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    ifs(root, types, &mut found);
    found
}

fn ifs(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "if_statement"
        && let Some(condition) = child(node, "boolean_expression").and_then(|c| c.children.first())
        && let Some(call) = as_call(core(condition)).filter(|c| c.name == "ContainsKey" && c.args.len() == 1)
        && type_of(types, call.receiver).is_some_and(|t| is_generic(t, "System.Collections.Generic", &DICTIONARIES))
        && stable_key(call.args[0])
        && let Some(then) = child(node, "embedded_statement")
        && reads(then, &text(call.receiver), &text(call.args[0]))
    {
        found.push(call.node.span);
    }
    node.children.iter().for_each(|c| ifs(c, types, found));
}

/// Whether the statement reads `receiver[key]` outside a lambda, other than to write to it.
fn reads(node: &SyntaxNode, receiver: &str, key: &str) -> bool {
    if super::tree::DEFERRED.contains(&node.kind.as_str()) {
        return false;
    }
    match written(node, receiver, key) {
        Some(rest) => rest.iter().any(|c| reads(c, receiver, key)),
        None => is_indexer_of(node, receiver, key) || node.children.iter().any(|c| reads(c, receiver, key)),
    }
}

fn is_indexer_of(node: &SyntaxNode, receiver: &str, key: &str) -> bool {
    match node.children.as_slice() {
        [target, open, list, close] if node.kind == "primary_expression" && text(open) == "[" && text(close) == "]" => text(target) == receiver && text(list) == key,
        _ => false,
    }
}

/// For `receiver[key] = value`, `receiver[key] += value` and `receiver[key]++`: the parts of the
/// node that are not the written element, so the element itself is no read.
fn written<'n>(node: &'n SyntaxNode, receiver: &str, key: &str) -> Option<&'n [SyntaxNode]> {
    match node.children.as_slice() {
        [target, op, rest @ ..] if op.kind == "assignment_operator" && is_indexer_of(core(target), receiver, key) => Some(rest),
        [target, op] if matches!(text(op).as_str(), "++" | "--") && is_indexer_of(core(target), receiver, key) => Some(&[]),
        [op, target] if matches!(text(op).as_str(), "++" | "--") && is_indexer_of(core(target), receiver, key) => Some(&[]),
        _ => None,
    }
}
