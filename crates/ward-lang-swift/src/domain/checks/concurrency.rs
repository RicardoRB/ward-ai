//! `swift-incompatible-concurrency-annotation`: a public declaration that uses `@MainActor`, a
//! `@Sendable` closure or a `Sendable` requirement without `@preconcurrency`.
use super::access::access_modifiers;
use super::trees::{child, descendants, has_token, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const DECLARATIONS: &[&str] = &[
    "class_declaration", "struct_declaration", "enum_declaration", "actor_declaration", "protocol_declaration", "function_declaration", "initializer_declaration",
    "variable_declaration", "typealias_declaration",
];
const HEADS: &[&str] = &["function_head", "initializer_head", "variable_declaration_head"];

/// Each public declaration that mentions a main-actor or sendable annotation and is not
/// `@preconcurrency`.
#[must_use]
pub fn incompatible_concurrency_annotation(root: &SyntaxNode) -> Vec<Span> {
    DECLARATIONS.iter().flat_map(|kind| descendants(root, kind)).filter(|d| public(d) && !attributes(d).contains(&"preconcurrency") && uses_concurrency(d)).map(|d| d.span).collect()
}

fn public(declaration: &SyntaxNode) -> bool {
    access_modifiers(declaration).iter().any(|m| m.children.len() == 1 && leaves(m).first().and_then(|l| token(l)).is_some_and(|t| t == "public" || t == "open"))
}

/// The names of the attributes of the declaration itself, not of its parameters or body.
fn attributes(declaration: &SyntaxNode) -> Vec<&str> {
    let heads = declaration.children.iter().filter(|c| HEADS.contains(&c.kind.as_str()));
    std::iter::once(declaration)
        .chain(heads)
        .filter_map(|owner| child(owner, "attributes"))
        .flat_map(|attrs| descendants(attrs, "attribute_name"))
        .filter_map(|name| leaves(name).first().copied().and_then(token))
        .collect()
}

fn uses_concurrency(declaration: &SyntaxNode) -> bool {
    attributes(declaration).contains(&"MainActor") || sendable_closure(declaration) || sendable_requirement(declaration)
}

fn sendable_closure(declaration: &SyntaxNode) -> bool {
    let signature = child(declaration, "function_signature").or_else(|| child(declaration, "parameter_clause"));
    signature.into_iter().flat_map(|s| descendants(s, "attribute_name")).any(|name| has_token(name, "Sendable"))
}

fn sendable_requirement(declaration: &SyntaxNode) -> bool {
    child(declaration, "generic_where_clause").is_some_and(|clause| has_token(clause, "Sendable"))
}
