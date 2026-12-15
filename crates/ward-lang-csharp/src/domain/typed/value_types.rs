//! The rules on a value passed where an object is expected: `ReferenceEquals` on a value type
//! (`reference-equals-on-value-type`) and `ArgumentNullException.ThrowIfNull` on a value type
//! (`throw-if-null-value-type-argument`). The call must resolve to the library method, and the
//! argument must have a known type: a keyword value type, `T?`, or a struct or enum this file
//! declares.

use super::library::{FACT_KINDS, call_parts, type_of};
use super::tree::type_declarations;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;

pub(super) const KINDS: &[&str] = FACT_KINDS;

/// A call that resolves to the library method `name` of `owner`, with its arguments.
struct Call<'a> {
    span: Span,
    args: Vec<&'a SyntaxNode>,
}

fn calls<'a>(root: &'a SyntaxNode, types: &UnitTypeFacts, owner: &str, name: &str) -> Vec<Call<'a>> {
    let mut found = Vec::new();
    collect(root, types, (owner, name), &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, types: &UnitTypeFacts, wanted: (&str, &str), found: &mut Vec<Call<'a>>) {
    let resolves = |t: &ward_analysis_api::domain::types::CallTarget| t.name == wanted.1 && t.declaring_type.as_ref().is_some_and(|d| d.name == wanted.0);
    if let Some((_, args)) = call_parts(node).filter(|_| types.call_target(&node.span).is_some_and(resolves)) {
        found.push(Call { span: node.span, args });
    }
    node.children.iter().for_each(|c| collect(c, types, wanted, found));
}

/// The names of the structs and enums the tree declares.
fn value_declarations(root: &SyntaxNode) -> Vec<String> {
    type_declarations(root).into_iter().filter(|d| matches!(d.node.kind.as_str(), "struct_declaration" | "enum_declaration")).map(|d| d.name).collect()
}

/// Whether the argument is a value type, `T?` included.
fn is_value(types: &UnitTypeFacts, declared: &[String], argument: &SyntaxNode) -> bool {
    let Some(ty) = type_of(types, argument).filter(|t| t.array_depth == 0) else { return false };
    ty.primitive || ty.name == "System.Nullable" || declared.iter().any(|n| ty.name == *n || ty.name.ends_with(&format!(".{n}")))
}

pub(super) fn reference_equals(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let declared = value_declarations(root);
    calls(root, types, "System.Object", "ReferenceEquals")
        .into_iter()
        .filter(|c| c.args.len() == 2 && c.args.iter().any(|a| is_value(types, &declared, a)))
        .map(|c| c.span)
        .collect()
}

pub(super) fn throw_if_null(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let declared = value_declarations(root);
    calls(root, types, "System.ArgumentNullException", "ThrowIfNull")
        .into_iter()
        .filter(|c| matches!(c.args.len(), 1 | 2) && is_value(types, &declared, c.args[0]))
        .map(|c| c.span)
        .collect()
}
