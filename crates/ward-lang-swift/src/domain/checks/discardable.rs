//! `swift-redundant-discardable-let`: `let _ =` where `_ =` would do.
use super::trees::{attribute_name, child, children, compact, descendants, has_token, token};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const TYPES: [&str; 3] = ["class_declaration", "struct_declaration", "enum_declaration"];

/// A `let _ =` is needed in a closure or a property, which may be a result builder body, and in a
/// function or subscript whose body a result builder transforms. The nearest of these decides.
#[must_use]
pub fn redundant_discardable_let(root: &SyntaxNode) -> Vec<Span> {
    let builders: HashSet<String> = TYPES
        .iter()
        .flat_map(|kind| descendants(root, kind))
        .filter(|declaration| attribute_names(declaration).any(|name| name == "resultBuilder"))
        .filter_map(type_name)
        .collect();
    let mut found = Vec::new();
    walk(root, false, &builders, &mut found);
    found
}

fn walk(node: &SyntaxNode, needed: bool, builders: &HashSet<String>, found: &mut Vec<Span>) {
    let needed = match node.kind.as_str() {
        "closure_expression" | "variable_declaration" => true,
        "function_declaration" => is_transformed(node, child(node, "function_head"), builders) || is_view_modifier_body(node),
        "subscript_declaration" => is_transformed(node, child(node, "subscript_head"), builders),
        _ => needed,
    };
    if !needed && node.kind == "constant_declaration" && discards(node) {
        found.push(node.span);
    }
    node.children.iter().for_each(|child| walk(child, needed, builders, found));
}

fn discards(declaration: &SyntaxNode) -> bool {
    let [first, second, ..] = declaration.children.as_slice() else {
        return false;
    };
    let initializer = match second.kind.as_str() {
        "pattern_initializer_list" => child(second, "pattern_initializer"),
        _ => Some(second),
    };
    token(first) == Some("let")
        && initializer.is_some_and(|initializer| {
            child(initializer, "initializer").is_some() && initializer.children.first().is_some_and(|pattern| compact(pattern) == "_")
        })
}

fn attribute_names(head: &SyntaxNode) -> impl Iterator<Item = String> {
    children(head, "attributes")
        .flat_map(|attributes| descendants(attributes, "attribute_name"))
        .map(attribute_name)
}

fn type_name(declaration: &SyntaxNode) -> Option<String> {
    ["class_name", "struct_name", "enum_name"]
        .iter()
        .find_map(|kind| descendants(declaration, kind).first().map(|name| compact(name)))
}

/// Whether a builder attribute makes the body of `declaration` a result builder body: a `return`
/// of its own turns the transform off.
fn is_transformed(declaration: &SyntaxNode, head: Option<&SyntaxNode>, builders: &HashSet<String>) -> bool {
    head.is_some_and(|head| attribute_names(head).any(|name| name.ends_with("Builder") || builders.contains(&name)))
        && !returns(declaration)
}

/// Whether `node` holds a `return` that is not inside a closure or a function of its own.
fn returns(node: &SyntaxNode) -> bool {
    node.children.iter().any(|child| {
        child.kind == "return_statement"
            || (!matches!(child.kind.as_str(), "closure_expression" | "function_declaration") && returns(child))
    })
}

/// `body(content:)` and `makeBody(configuration:)` returning `some`, which SwiftUI declares as
/// result builders.
fn is_view_modifier_body(function: &SyntaxNode) -> bool {
    let parameter = match child(function, "function_name").map(compact).as_deref() {
        Some("body") => "content",
        Some("makeBody") => "configuration",
        _ => return false,
    };
    child(function, "function_signature").is_some_and(|signature| {
        has_token(signature, parameter) && has_token(signature, "some") && !returns(function)
    })
}
