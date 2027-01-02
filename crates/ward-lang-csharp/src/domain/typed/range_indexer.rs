//! `range-indexer-instead-of-as-span`: a range indexer of a string or an array whose copy is
//! only converted to a span or a memory (`ReadOnlySpan<char> part = text[1..3];`), and
//! `Substring` passed to `Parse` or `TryParse` of a number, which have span overloads from
//! .NET 5 on. The indexed value must be a known string or one-dimensional array and the
//! declared type a span or memory type: an explicit cast or a `var` keeps the copy and is not
//! reported. A range indexer given as an argument is left out: such a call has no resolved target.

use super::framework::targets_net;
use super::library::{FACT_KINDS, as_call, call_parts, core, is_type, type_of};
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("range-indexer-instead-of-as-span", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
/// The numeric types, by the keyword or the type name that precedes `Parse`.
const NUMBERS: [&str; 18] = [
    "byte", "sbyte", "short", "ushort", "int", "uint", "long", "ulong", "float", "double", "Byte", "SByte", "Int16", "UInt16", "Int32", "UInt32", "Int64", "UInt64",
];
/// The first release of .NET where the span overloads of `Parse` and `TryParse` exist under `net<n>.0`.
const PARSE_FROM: u32 = 5;

/// What a range indexer is applied to.
#[derive(Clone, Copy)]
enum Source {
    Text,
    Array,
}

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    match node.kind.as_str() {
        "local_variable_declaration" => declared(node, types, found),
        "primary_expression" => found.extend(parsed_substring(node, types)),
        _ => {}
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

/// `ReadOnlySpan<char> part = text[1..3];`
fn declared(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    let Some(target) = child(node, "local_variable_type").map(|t| text(t).replace("System.", "")) else { return };
    for declarator in children(node, "local_variable_declarator") {
        let Some(value) = child(declarator, "local_variable_initializer").and_then(|i| i.children.first()) else { continue };
        let value = core(value);
        if range_source(value, types).is_some_and(|source| accepts(source, &target)) {
            found.push(value.span);
        }
    }
}

fn accepts(source: Source, target: &str) -> bool {
    match source {
        Source::Text => target == "ReadOnlySpan<char>",
        Source::Array => ["ReadOnlySpan<", "ReadOnlyMemory<", "Span<", "Memory<"].iter().any(|t| target.starts_with(t)),
    }
}

/// `number.Parse(text.Substring(..))` and `number.TryParse(text.Substring(..), out value)`.
fn parsed_substring(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<Span> {
    let (_, args) = call_parts(node)?;
    let call = as_call(node)?;
    let wanted = match call.name.as_str() {
        "Parse" => 1,
        "TryParse" => 2,
        _ => return None,
    };
    let substring = as_call(core(args.first()?)).filter(|s| s.name == "Substring" && (1..=2).contains(&s.args.len()) && is_type(type_of(types, s.receiver), "System.String"));
    (args.len() == wanted && NUMBERS.contains(&text(call.receiver).as_str()) && targets_net(types, PARSE_FROM) && substring.is_some()).then_some(node.span)
}

/// What `node` indexes with a range, when it is `value[range]` over a known string or array.
fn range_source(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<Source> {
    let [receiver, open, list, close] = node.children.as_slice() else { return None };
    if node.kind != "primary_expression" || text(open) != "[" || text(close) != "]" {
        return None;
    }
    let [argument] = list.children.as_slice() else { return None };
    if !is_range(argument) {
        return None;
    }
    let ty = type_of(types, receiver)?;
    match (ty.name.as_str(), ty.array_depth) {
        ("System.String", 0) => Some(Source::Text),
        (_, 1) => Some(Source::Array),
        _ => None,
    }
}

/// Whether the node is a range such as `1..3`, `..n` or `^2..`, under the nodes that wrap it.
fn is_range(node: &SyntaxNode) -> bool {
    match node.children.as_slice() {
        _ if node.kind == "range_expression" && node.children.iter().any(|c| text(c) == "..") => true,
        [only] => is_range(only),
        _ => false,
    }
}
