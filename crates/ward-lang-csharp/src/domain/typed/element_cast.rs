//! `cast-or-of-type-incompatible`: `Cast<T>()` or `OfType<T>()` on a sequence of one primitive
//! numeric, `bool` or `char` type with `T` another of them. No conversion between two such
//! types is an identity, reference, boxing or unboxing conversion, so `Cast` throws and `OfType`
//! returns nothing. The element type comes from the facts of the receiver and `T` is a keyword.

use super::library::{FACT_KINDS, call_parts, core, type_of};
use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("cast-or-of-type-incompatible", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
/// The C# keyword of each primitive type and its full name.
const PRIMITIVES: [(&str, &str); 13] = [
    ("int", "System.Int32"),
    ("long", "System.Int64"),
    ("short", "System.Int16"),
    ("byte", "System.Byte"),
    ("sbyte", "System.SByte"),
    ("uint", "System.UInt32"),
    ("ulong", "System.UInt64"),
    ("ushort", "System.UInt16"),
    ("double", "System.Double"),
    ("float", "System.Single"),
    ("decimal", "System.Decimal"),
    ("bool", "System.Boolean"),
    ("char", "System.Char"),
];
/// The generic sequences whose first type argument is the element.
const SEQUENCES: [&str; 9] = [
    "IEnumerable", "List", "IList", "ICollection", "IReadOnlyList", "IReadOnlyCollection", "HashSet", "Queue", "Stack",
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if incompatible(node, types) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

fn incompatible(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some((callee, args)) = call_parts(node) else { return false };
    let [receiver, dot, name, arguments] = callee.children.as_slice() else { return false };
    if callee.kind != "primary_expression" || text(dot) != "." || !args.is_empty() || !matches!(text(name).as_str(), "Cast" | "OfType") {
        return false;
    }
    let wanted = child(arguments, "type_argument").map(text).and_then(|t| full_name(&t));
    let element = type_of(types, core(receiver)).and_then(element_of);
    matches!((element, wanted), (Some(have), Some(want)) if have != want)
}

fn full_name(keyword: &str) -> Option<&'static str> {
    PRIMITIVES.iter().find(|(k, _)| *k == keyword).map(|(_, full)| *full)
}

/// The primitive element type of a known sequence or array.
fn element_of(ty: &TypeRef) -> Option<&'static str> {
    let name = if ty.array_depth == 1 && ty.arguments.is_empty() {
        ty.name.as_str()
    } else if ty.array_depth == 0 && SEQUENCES.iter().any(|s| ty.name == format!("System.Collections.Generic.{s}")) {
        match ty.arguments.as_slice() {
            [only] if only.array_depth == 0 && only.arguments.is_empty() => only.name.as_str(),
            _ => return None,
        }
    } else {
        return None;
    };
    PRIMITIVES.iter().find(|(_, full)| *full == name).map(|(_, full)| *full)
}
