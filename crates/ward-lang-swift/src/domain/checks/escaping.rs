//! `swift-unneeded-escaping`: an `@escaping` closure parameter that the body only calls directly.
use super::access::access_modifiers;
use super::trees::{child, children, descendants, has_token, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const TYPES: &[&str] = &["class_declaration", "struct_declaration", "enum_declaration", "actor_declaration"];

/// The `@escaping` attribute of each closure parameter that is only called and never stored, passed
/// on, returned or captured. A method of a type that can conform to a protocol is left out, as its
/// requirement may force the attribute.
#[must_use]
pub fn unneeded_escaping(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, false, &mut found);
    found
}

fn visit(node: &SyntaxNode, conforming: bool, found: &mut Vec<Span>) {
    let kind = node.kind.as_str();
    if kind == "function_declaration" && (!conforming || private(node)) && !has_token(child(node, "function_head").unwrap_or(node), "override") {
        found.extend(function(node));
    }
    let inner = match kind {
        "code_block" | "closure_expression" => false,
        "extension_declaration" => true,
        _ if TYPES.contains(&kind) => child(node, "type_inheritance_clause").is_some(),
        _ => conforming,
    };
    node.children.iter().for_each(|c| visit(c, inner, found));
}

fn private(function: &SyntaxNode) -> bool {
    access_modifiers(function).iter().any(|m| leaves(m).first().and_then(|l| token(l)).is_some_and(|t| t == "private" || t == "fileprivate"))
}

fn function(function: &SyntaxNode) -> Vec<Span> {
    let Some(body) = child(function, "function_body") else { return Vec::new() };
    let Some(parameters) = child(function, "function_signature").and_then(|s| child(s, "parameter_clause")) else { return Vec::new() };
    descendants(parameters, "parameter")
        .into_iter()
        .filter_map(|parameter| {
            let annotation = child(parameter, "type_annotation")?;
            let attributes = child(annotation, "attributes").filter(|a| has_token(a, "escaping"))?;
            let is_function = child(annotation, "type_")?.children.first().is_some_and(|t| t.kind == "function_type");
            let name = leaves(child(parameter, "local_parameter_name")?).last().copied().and_then(token)?;
            (is_function && only_called(body, name)).then_some(attributes.span)
        })
        .collect()
}

fn only_called(body: &SyntaxNode, name: &str) -> bool {
    let (mut total, mut calls) = (0, 0);
    scan(body, name, true, &mut total, &mut calls);
    calls > 0 && calls == total
}

fn scan(node: &SyntaxNode, name: &str, direct: bool, total: &mut usize, calls: &mut usize) {
    if node.kind == "Identifier" && token(node) == Some(name) {
        *total += 1;
    }
    if direct && node.kind == "postfix_expression" && is_call_of(node, name) {
        *calls += 1;
    }
    let inner = direct && !matches!(node.kind.as_str(), "closure_expression" | "function_declaration" | "initializer_declaration");
    node.children.iter().for_each(|c| scan(c, name, inner, total, calls));
}

fn is_call_of(node: &SyntaxNode, name: &str) -> bool {
    let [callee, clause, ..] = node.children.as_slice() else { return false };
    clause.kind == "function_call_argument_clause"
        && callee.kind == "postfix_expression"
        && callee.children.len() == 1
        && children(callee, "primary_expression").next().is_some_and(|p| leaves(p).len() == 1 && leaves(p).first().and_then(|l| token(l)) == Some(name))
}
