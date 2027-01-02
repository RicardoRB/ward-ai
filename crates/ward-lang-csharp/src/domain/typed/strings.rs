//! The rules on text built from strings: `StringBuilder.Append` or `Insert` given the `ToString()`
//! of a primitive (`string-builder-typed-overload`), and a concatenation of `Substring` results
//! (`span-based-string-concat`, only where the project targets a framework with the span
//! overloads of `string.Concat`).

use super::framework::targets_net;
use super::library::{FACT_KINDS, MemberCall, as_call, core, is_type, member_calls, type_of};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("string-builder-typed-overload", (KINDS, &[FactKind::Type], builder_typed_overload)),
    ("span-based-string-concat", (KINDS, &[FactKind::Type], span_concat)),
];

/// The most operands of a concatenation that a call to `Concat` can replace.
const MAX_CONCAT_OPERANDS: usize = 4;

pub(super) const KINDS: &[&str] = FACT_KINDS;
const STRING: &str = "System.String";
const BUILDER: &str = "System.Text.StringBuilder";
/// The primitives that `StringBuilder.Append` and `Insert` have an overload for.
const APPENDABLE: [&str; 13] = ["Boolean", "Byte", "SByte", "Char", "Decimal", "Double", "Single", "Int16", "UInt16", "Int32", "UInt32", "Int64", "UInt64"];
/// The first release of .NET with the `ReadOnlySpan<char>` overloads of `string.Concat` under `net<n>.0`.
const SPAN_CONCAT_FROM: u32 = 5;

pub(super) fn builder_typed_overload(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    member_calls(root)
        .into_iter()
        .filter(|c| is_type(type_of(types, c.receiver), BUILDER))
        .filter(|c| match (c.name.as_str(), c.args.as_slice()) {
            ("Append", [value]) | ("Insert", [_, value]) => primitive_to_string(value, types),
            _ => false,
        })
        .map(|c| c.node.span)
        .collect()
}

/// Whether `value` is `primitive.ToString()` with no argument.
fn primitive_to_string(value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    as_call(core(value)).is_some_and(|call| call.name == "ToString" && call.args.is_empty() && type_of(types, call.receiver).is_some_and(|t| t.array_depth == 0 && APPENDABLE.iter().any(|p| t.name == format!("System.{p}"))))
}

pub(super) fn span_concat(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    if targets_net(types, SPAN_CONCAT_FROM) {
        visit(root, types, &mut found);
    }
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if let Some(call) = as_call(node).filter(is_string_concat) {
        if concatenates_substring(&call.args, types) {
            found.push(node.span);
        }
    } else if is_plus(node) {
        let operands = operands(node);
        if operands.len() <= MAX_CONCAT_OPERANDS && concatenates_substring(&operands, types) {
            found.push(node.span);
        }
        return operands.iter().for_each(|o| visit(o, types, found));
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

fn is_string_concat(call: &MemberCall<'_>) -> bool {
    call.name == "Concat" && matches!(text(call.receiver).as_str(), "string" | "String" | "System.String") && (2..=MAX_CONCAT_OPERANDS).contains(&call.args.len())
}

fn is_plus(node: &SyntaxNode) -> bool {
    matches!(node.children.as_slice(), [_, op, _] if text(op) == "+")
}

/// The operands of a chain of `+`, left to right, under the nodes that only wrap them.
fn operands(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    match node.children.as_slice() {
        [left, op, right] if text(op) == "+" => operands_of(left).into_iter().chain(operands_of(right)).collect(),
        _ => vec![node],
    }
}

fn operands_of(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    operands(core(node))
}

/// Whether every operand is a string and one of them is a `Substring` of a string.
fn concatenates_substring(operands: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    let string = |n: &SyntaxNode| is_type(type_of(types, n), STRING);
    operands.iter().all(|o| string(o)) && operands.iter().any(|o| as_call(core(o)).is_some_and(|c| c.name == "Substring" && (1..=2).contains(&c.args.len()) && string(c.receiver)))
}
