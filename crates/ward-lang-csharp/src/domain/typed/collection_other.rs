//! `collection-expression-other`: a local or field with an explicit type whose initializer is built
//! in a way a collection expression (`[...]`) replaces, for three of the shapes the language gives:
//! `stackalloc T[] { ... }` for a `Span<T>` or `ReadOnlySpan<T>`; `Create(a, b, ...)` of the
//! immutable collection that the variable declares; and an empty `new List<T>()`, `new HashSet<T>()`
//! of exactly the declared type. The project must compile with C# 12 or
//! later; an unknown version, or an unknown type, gives no finding. A `Create` with one argument
//! stays out, since that argument may be an array that is the whole content.

use super::collection_expression::declared_initializers;
use super::library::{as_call, core, type_of};
use super::project::{CSHARP_12, lang_major};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("collection-expression-other", (KINDS, &[FactKind::Type], find)),
];

/// The children of `new T()`: `new`, the type, and the empty argument list.
const EMPTY_CREATION_PARTS: usize = 4;

pub(super) const KINDS: &[&str] = &["type_", "primary_expression"];

const SPANS: [&str; 2] = ["System.Span", "System.ReadOnlySpan"];
const IMMUTABLE: [&str; 5] = ["ImmutableArray", "ImmutableList", "ImmutableHashSet", "ImmutableSortedSet", "ImmutableStack"];
const EMPTY_NEW: [&str; 2] = ["System.Collections.Generic.List", "System.Collections.Generic.HashSet"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    if lang_major(types) >= Some(CSHARP_12) {
        visit(root, types, &mut found);
    }
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if let Some((ty, initializers)) = declared_initializers(node)
        && let Some(declared) = type_of(types, ty).filter(|t| t.array_depth == 0)
    {
        let values = initializers.into_iter().filter_map(|i| i.children.first()).map(core);
        found.extend(values.filter(|v| replaceable(v, declared, types)).map(|v| v.span));
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

fn replaceable(value: &SyntaxNode, declared: &TypeRef, types: &UnitTypeFacts) -> bool {
    stackalloc(value, declared) || immutable_create(value, declared) || empty_new(value, declared, types)
}

fn stackalloc(value: &SyntaxNode, declared: &TypeRef) -> bool {
    SPANS.contains(&declared.name.as_str()) && value.kind == "stackalloc_expression" && value.children.iter().any(|c| c.kind == "stackalloc_initializer")
}

fn immutable_create(value: &SyntaxNode, declared: &TypeRef) -> bool {
    let Some(call) = as_call(value) else { return false };
    let Some(short) = declared.name.strip_prefix("System.Collections.Immutable.") else { return false };
    IMMUTABLE.contains(&short) && call.name == "Create" && text(call.receiver) == short && call.args.len() >= 2
}

fn empty_new(value: &SyntaxNode, declared: &TypeRef, types: &UnitTypeFacts) -> bool {
    let plain = value.kind == "object_creation_expression" && value.children.len() == EMPTY_CREATION_PARTS && text(value).ends_with("()");
    plain && EMPTY_NEW.contains(&declared.name.as_str()) && type_of(types, value).is_some_and(|made| made == declared)
}
