//! `int-ptr-operator-behavior-change`: an expression whose result differs between a project built
//! against .NET 6 and one built against .NET 7 or later, where `IntPtr` and `UIntPtr` got built-in
//! operators. Inside a `checked` context, `+` or `-` with an `int` and the conversion to a pointer
//! now throw on overflow; outside one, the conversions between the native integer and
//! `long`, `ulong`, `int` or `uint` no longer throw. Only projects whose every target is .NET 7 or later are read.

use super::framework::targets_net;
use super::library::{FACT_KINDS, type_of};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("int-ptr-operator-behavior-change", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const FROM: u32 = 7;
const INT_PTR: &str = "System.IntPtr";
const UINT_PTR: &str = "System.UIntPtr";
/// The written types of a cast and the type of the operand it narrows or widens, outside a `checked` context.
const CONVERSIONS: [(&[&str], &str); 4] = [
    (&["IntPtr", "System.IntPtr"], "System.Int64"),
    (&["UIntPtr", "System.UIntPtr"], "System.UInt64"),
    (&["int", "Int32", "System.Int32"], INT_PTR),
    (&["uint", "UInt32", "System.UInt32"], UINT_PTR),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    if targets_net(types, FROM) {
        visit(root, types, false, &mut found);
    }
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, checked: bool, found: &mut Vec<Span>) {
    let checked = match node.kind.as_str() {
        "checked_expression" | "checked_statement" => true,
        "unchecked_expression" | "unchecked_statement" => false,
        _ => checked,
    };
    if changes(node, types, checked) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, types, checked, found));
}

fn changes(node: &SyntaxNode, types: &UnitTypeFacts, checked: bool) -> bool {
    match node.children.as_slice() {
        [_, target, _, operand] if node.kind == "cast_expression" => (if checked { to_pointer } else { narrows })(target, operand, types),
        [left, op, right] if checked && node.kind == "shift_expression" && matches!(text(op).as_str(), "+" | "-") => offset(left, right, types),
        _ => false,
    }
}

/// The expression that carries a type fact: the first `primary_expression` under the wrappers.
fn value(node: &SyntaxNode) -> &SyntaxNode {
    match node.children.as_slice() {
        [only] if node.kind != "primary_expression" => value(only),
        _ => node,
    }
}

fn has_type(node: &SyntaxNode, types: &UnitTypeFacts, name: &str) -> bool {
    type_of(types, value(node)).is_some_and(|t| t.array_depth == 0 && t.name == name)
}

fn is_native(node: &SyntaxNode, types: &UnitTypeFacts, name: &str) -> bool {
    type_of(types, value(node)).is_some_and(|t| !t.primitive && t.array_depth == 0 && t.name == name)
}

/// `IntPtr` or `UIntPtr`; `nint` and `nuint` carry the primitive mark and keep the old behavior.
fn native(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
    is_native(node, types, INT_PTR) || is_native(node, types, UINT_PTR)
}

/// `(void*)native` in a checked context.
fn to_pointer(target: &SyntaxNode, operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    text(target).ends_with('*') && native(types, operand)
}

/// `native + 2` or `native - 2` in a checked context.
fn offset(left: &SyntaxNode, right: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    native(types, left) && has_type(right, types, "System.Int32")
}

/// The cast between a native integer and a fixed-size one, outside a checked context.
fn narrows(target: &SyntaxNode, operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let written = text(target);
    CONVERSIONS.iter().any(|(names, from)| names.contains(&written.as_str()) && (if from.ends_with("IntPtr") { is_native(operand, types, from) } else { has_type(operand, types, from) }))
}
