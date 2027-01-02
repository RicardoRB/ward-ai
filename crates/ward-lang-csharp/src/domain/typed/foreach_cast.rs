//! `hidden-explicit-cast`: a `foreach` that declares the iteration variable with a type other
//! than `object` over a generic collection or an array of `object`. The compiler casts each
//! element behind the scenes; `Cast<T>()` writes the cast where it can be seen. Both the
//! collection and the written type must be known, and a `var` or `dynamic` variable is left alone.
//! Only `object` elements are decided: another element type may convert implicitly.

use super::library::{core, type_of};
use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("hidden-explicit-cast", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["type_", "primary_expression"];

const OBJECT: &str = "System.Object";
const SEQUENCES: [&str; 9] = ["IEnumerable", "List", "IList", "ICollection", "IReadOnlyList", "IReadOnlyCollection", "HashSet", "Queue", "Stack"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "foreach_statement" && casts_hidden(node, types) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

fn casts_hidden(foreach: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(declared) = child(foreach, "local_variable_type").and_then(|t| child(t, "type_")) else { return false };
    let Some(at) = foreach.children.iter().position(|c| text(c) == "in") else { return false };
    let Some(collection) = foreach.children.get(at + 1) else { return false };
    let declared_known = type_of(types, declared).is_some_and(|t| t.name != OBJECT || t.array_depth > 0);
    declared_known && text(declared) != "dynamic" && type_of(types, core(collection)).is_some_and(object_elements)
}

fn object_elements(ty: &TypeRef) -> bool {
    let is_object = |t: &TypeRef| t.name == OBJECT && t.array_depth == 0 && t.arguments.is_empty();
    if ty.array_depth == 1 {
        return is_object(&TypeRef { array_depth: 0, ..ty.clone() });
    }
    ty.array_depth == 0 && SEQUENCES.iter().any(|s| ty.name == format!("System.Collections.Generic.{s}")) && matches!(ty.arguments.as_slice(), [only] if is_object(only))
}
