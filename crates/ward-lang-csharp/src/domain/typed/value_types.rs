//! The rules on calls that take a reference but are given a value: `object.ReferenceEquals` on a
//! value type (`reference-equals-on-value-type`), `ArgumentNullException.ThrowIfNull` on a value
//! type (`throw-if-null-value-type-argument`), and `Buffer.BlockCopy` with a count that is an
//! element count (`block-copy-count-in-elements`). The argument types must be known.

use super::library::{FACT_KINDS, core, member_calls, type_of};
use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("reference-equals-on-value-type", (KINDS, &[FactKind::Type, FactKind::Shape], reference_equals)),
    ("throw-if-null-value-type-argument", (KINDS, &[FactKind::Type, FactKind::Shape], throw_if_null)),
    ("block-copy-count-in-elements", (KINDS, &[FactKind::Type], block_copy_count)),
];

/// The arguments of `Buffer.BlockCopy`: source, offset, destination, offset and count.
const BLOCK_COPY_ARGS: usize = 5;

pub(super) const KINDS: &[&str] = FACT_KINDS;
const PRIMITIVES: [&str; 13] = ["Boolean", "Byte", "SByte", "Char", "Decimal", "Double", "Single", "Int16", "UInt16", "Int32", "UInt32", "Int64", "UInt64"];
/// The element types that are one byte wide.
const BYTE_WIDE: [&str; 3] = ["Byte", "SByte", "Boolean"];

/// The library structs a rule here knows by name, besides the numeric primitives.
const LIBRARY_STRUCTS: [&str; 5] = ["DateTime", "DateTimeOffset", "TimeSpan", "Guid", "Nullable"];

/// The kind and name of each type the tree declares.
struct Declared {
    value: bool,
    name: String,
}

fn declared_types(node: &SyntaxNode, found: &mut Vec<Declared>) {
    let value = match node.kind.as_str() {
        "struct_declaration" | "union_declaration" | "enum_declaration" => Some(true),
        "class_declaration" | "interface_declaration" | "record_declaration" | "delegate_declaration" => Some(false),
        _ => None,
    };
    if let (Some(value), Some(name)) = (value, child(node, "identifier")) {
        found.push(Declared { value, name: text(name) });
    }
    node.children.iter().for_each(|c| declared_types(c, found));
}

/// Whether `node` is a value of a primitive, of a library struct, or of a struct or enum the
/// tree declares once under that name.
fn is_value(node: &SyntaxNode, types: &UnitTypeFacts, declared: &[Declared]) -> bool {
    let Some(ty) = type_of(types, node).filter(|t| t.array_depth == 0) else { return false };
    if ty.name.starts_with("System.") {
        let simple = &ty.name["System.".len()..];
        return PRIMITIVES.contains(&simple) || LIBRARY_STRUCTS.contains(&simple);
    }
    let named: Vec<&Declared> = declared.iter().filter(|d| ty.name == d.name || ty.name.ends_with(&format!(".{}", d.name))).collect();
    matches!(named.as_slice(), [only] if only.value)
}

pub(super) fn reference_equals(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut declared = Vec::new();
    declared_types(root, &mut declared);
    member_calls(root)
        .into_iter()
        .filter(|c| c.name == "ReferenceEquals" && c.args.len() == 2 && matches!(text(c.receiver).as_str(), "object" | "Object" | "System.Object"))
        .filter(|c| c.args.iter().any(|a| is_value(a, types, &declared)))
        .map(|c| c.node.span)
        .collect()
}

pub(super) fn throw_if_null(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut declared = Vec::new();
    declared_types(root, &mut declared);
    member_calls(root)
        .into_iter()
        .filter(|c| c.name == "ThrowIfNull" && (1..=2).contains(&c.args.len()) && matches!(text(c.receiver).as_str(), "ArgumentNullException" | "System.ArgumentNullException"))
        .filter(|c| is_value(c.args[0], types, &declared))
        .map(|c| c.node.span)
        .collect()
}

pub(super) fn block_copy_count(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    member_calls(root)
        .into_iter()
        .filter(|c| c.name == "BlockCopy" && c.args.len() == BLOCK_COPY_ARGS && matches!(text(c.receiver).as_str(), "Buffer" | "System.Buffer"))
        .filter(|c| length_of(c.args[4]).is_some_and(|array| [c.args[0], c.args[2]].iter().any(|a| text(core(a)) == array && wider_than_a_byte(a, types))))
        .map(|c| c.node.span)
        .collect()
}

/// The text of `array` in the argument `array.Length`.
fn length_of(arg: &SyntaxNode) -> Option<String> {
    match core(arg).children.as_slice() {
        [array, dot, name] if text(dot) == "." && text(name) == "Length" => Some(text(array)),
        _ => None,
    }
}

/// Whether `node` is a one-dimensional array whose elements are wider than a byte.
fn wider_than_a_byte(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    type_of(types, node).is_some_and(|t| t.array_depth == 1 && PRIMITIVES.iter().any(|p| t.name == format!("System.{p}")) && !BYTE_WIDE.iter().any(|p| t.name == format!("System.{p}")))
}
