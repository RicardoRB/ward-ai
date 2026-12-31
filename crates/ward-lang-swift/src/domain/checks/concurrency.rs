//! `swift-incompatible-concurrency-annotation`: a public declaration that uses `@MainActor`, a
//! `@Sendable` closure or a `Sendable` requirement without `@preconcurrency`.
use super::access::access_modifiers;
use super::trees::{attribute_name, child, descendants, has_token, leaves, token};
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
    let mut found = Vec::new();
    visible_declarations(root, &mut found);
    found.retain(|d| !attributes(d).iter().any(|name| name == "preconcurrency") && uses_concurrency(d));
    found.sort_by_key(|d| d.span.start_offset());
    found.into_iter().map(|d| d.span).collect()
}

/// The public declarations that no enclosing type, extension or body hides from other modules.
fn visible_declarations<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if DECLARATIONS.contains(&node.kind.as_str()) && public(node) {
        found.push(node);
    }
    if !hides_members(node) {
        node.children.iter().for_each(|child| visible_declarations(child, found));
    }
}

/// Whether nothing declared in `node` is visible outside the module. An extension with no access
/// level may extend a public type, so it hides nothing.
fn hides_members(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "class_declaration" | "struct_declaration" | "enum_declaration" | "actor_declaration" | "protocol_declaration" => !public(node),
        "extension_declaration" => !public(node) && !access_modifiers(node).is_empty(),
        "function_body" | "initializer_body" | "closure_expression" => true,
        _ => false,
    }
}

fn public(declaration: &SyntaxNode) -> bool {
    access_modifiers(declaration).iter().any(|m| m.children.len() == 1 && leaves(m).first().and_then(|l| token(l)).is_some_and(|t| t == "public" || t == "open"))
}

/// The names of the attributes of the declaration itself, not of its parameters or body.
fn attributes(declaration: &SyntaxNode) -> Vec<String> {
    let heads = declaration.children.iter().filter(|c| HEADS.contains(&c.kind.as_str()));
    std::iter::once(declaration)
        .chain(heads)
        .filter_map(|owner| child(owner, "attributes"))
        .flat_map(|attrs| descendants(attrs, "attribute_name"))
        .map(attribute_name)
        .collect()
}

fn uses_concurrency(declaration: &SyntaxNode) -> bool {
    attributes(declaration).iter().any(|name| name == "MainActor") || sendable_closure(declaration) || sendable_requirement(declaration)
}

fn sendable_closure(declaration: &SyntaxNode) -> bool {
    let signature = child(declaration, "function_signature").or_else(|| child(declaration, "parameter_clause"));
    signature.into_iter().flat_map(|s| descendants(s, "attribute_name")).any(|name| attribute_name(name) == "Sendable")
}

fn sendable_requirement(declaration: &SyntaxNode) -> bool {
    child(declaration, "generic_where_clause").is_some_and(|clause| has_token(clause, "Sendable"))
}
