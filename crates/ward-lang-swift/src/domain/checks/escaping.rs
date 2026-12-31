//! `swift-unneeded-escaping`: an `@escaping` closure parameter that the body only calls directly.
use super::access::access_modifiers;
use super::trees::{compact, child, children, descendants, has_token, leaves, token};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The parameters of the file's functions that are both `@escaping` and `@autoclosure`, by function
/// name and argument label: an argument of one is wrapped in a closure that escapes.
type Autoclosures = HashSet<(String, Option<String>)>;

const TYPES: &[&str] = &["class_declaration", "struct_declaration", "enum_declaration", "actor_declaration"];

/// The `@escaping` attribute of each closure parameter that is only called and never stored, passed
/// on, returned or captured. A method of a type that can conform to a protocol is left out, as its
/// requirement may force the attribute.
#[must_use]
pub fn unneeded_escaping(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, false, &autoclosures(root), &mut found);
    found
}

fn autoclosures(root: &SyntaxNode) -> Autoclosures {
    let mut wrapped = Autoclosures::new();
    for function in descendants(root, "function_declaration") {
        let Some(name) = child(function, "function_name").and_then(|name| leaves(name).first().copied().and_then(token)) else {
            continue;
        };
        let parameters = child(function, "function_signature").and_then(|s| child(s, "parameter_clause"));
        for parameter in parameters.into_iter().flat_map(|clause| descendants(clause, "parameter")) {
            let attributes = child(parameter, "type_annotation").and_then(|annotation| child(annotation, "attributes"));
            if attributes.is_some_and(|a| has_token(a, "escaping") && has_token(a, "autoclosure")) {
                wrapped.insert((name.to_owned(), argument_label(parameter)));
            }
        }
    }
    wrapped
}

/// The label a call writes for the parameter.
fn argument_label(parameter: &SyntaxNode) -> Option<String> {
    let name = child(parameter, "external_parameter_name").or_else(|| child(parameter, "local_parameter_name"))?;
    leaves(name).last().copied().and_then(token).filter(|label| *label != "_").map(str::to_owned)
}

fn visit(node: &SyntaxNode, conforming: bool, wrapped: &Autoclosures, found: &mut Vec<Span>) {
    let kind = node.kind.as_str();
    if kind == "function_declaration" && (!conforming || private(node)) && !has_token(child(node, "function_head").unwrap_or(node), "override") {
        found.extend(function(node, wrapped));
    }
    let inner = match kind {
        "code_block" | "closure_expression" => false,
        "extension_declaration" => true,
        _ if TYPES.contains(&kind) => child(node, "type_inheritance_clause").is_some(),
        _ => conforming,
    };
    node.children.iter().for_each(|c| visit(c, inner, wrapped, found));
}

fn private(function: &SyntaxNode) -> bool {
    access_modifiers(function).iter().any(|m| leaves(m).first().and_then(|l| token(l)).is_some_and(|t| t == "private" || t == "fileprivate"))
}

fn function(function: &SyntaxNode, wrapped: &Autoclosures) -> Vec<Span> {
    let Some(body) = child(function, "function_body") else { return Vec::new() };
    let Some(parameters) = child(function, "function_signature").and_then(|s| child(s, "parameter_clause")) else { return Vec::new() };
    descendants(parameters, "parameter")
        .into_iter()
        .filter_map(|parameter| {
            let annotation = child(parameter, "type_annotation")?;
            let attributes = child(annotation, "attributes").filter(|a| has_token(a, "escaping"))?;
            let is_function = child(annotation, "type_")?.children.first().is_some_and(|t| t.kind == "function_type");
            let name = leaves(child(parameter, "local_parameter_name")?).last().copied().and_then(token)?;
            (is_function && only_called(body, name, wrapped)).then_some(attributes.span)
        })
        .collect()
}

/// The uses of one parameter seen so far.
struct Uses<'a> {
    name: &'a str,
    wrapped: &'a Autoclosures,
    total: usize,
    calls: usize,
}

fn only_called(body: &SyntaxNode, name: &str, wrapped: &Autoclosures) -> bool {
    let mut uses = Uses { name, wrapped, total: 0, calls: 0 };
    scan(body, true, &mut uses);
    uses.calls > 0 && uses.calls == uses.total
}

fn scan(node: &SyntaxNode, direct: bool, uses: &mut Uses<'_>) {
    if node.kind == "Identifier" && token(node) == Some(uses.name) {
        uses.total += 1;
    }
    if direct && node.kind == "postfix_expression" && is_call_of(node, uses.name) {
        uses.calls += 1;
    }
    let inner = direct && !matches!(node.kind.as_str(), "closure_expression" | "function_declaration" | "initializer_declaration");
    match autoclosure_callee(node, uses.wrapped) {
        Some(callee) => scan_call(node, inner, &callee, uses),
        None => node.children.iter().for_each(|c| scan(c, inner, uses)),
    }
}

/// The name a call writes, when some function of the file of that name takes an escaping autoclosure.
fn autoclosure_callee(node: &SyntaxNode, wrapped: &Autoclosures) -> Option<String> {
    let [callee, clause, ..] = node.children.as_slice() else { return None };
    if wrapped.is_empty() || clause.kind != "function_call_argument_clause" {
        return None;
    }
    let name = leaves(callee).last().copied().and_then(token)?;
    // a method of another object is not the function of the file
    let written = compact(callee);
    if written != name && written.strip_prefix("self.") != Some(name) {
        return None;
    }
    wrapped.iter().any(|(function, _)| function == name).then(|| name.to_owned())
}

fn scan_call(node: &SyntaxNode, direct: bool, callee: &str, uses: &mut Uses<'_>) {
    for part in &node.children {
        if part.kind != "function_call_argument_clause" {
            scan(part, direct, uses);
            continue;
        }
        let mut arguments = Vec::new();
        direct_arguments(part, &mut arguments);
        for argument in arguments {
            let label = child(argument, "label_identifier").and_then(|l| leaves(l).first().copied().and_then(token)).map(str::to_owned);
            let autoclosure = uses.wrapped.contains(&(callee.to_owned(), label));
            scan(argument, direct && !autoclosure, uses);
        }
    }
}

/// The arguments of this call, not those of the calls inside them.
fn direct_arguments<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for part in &node.children {
        match part.kind.as_str() {
            "function_call_argument" => out.push(part),
            "function_call_argument_list" => direct_arguments(part, out),
            _ => {}
        }
    }
}

fn is_call_of(node: &SyntaxNode, name: &str) -> bool {
    let [callee, clause, ..] = node.children.as_slice() else { return false };
    clause.kind == "function_call_argument_clause"
        && callee.kind == "postfix_expression"
        && callee.children.len() == 1
        && children(callee, "primary_expression").next().is_some_and(|p| leaves(p).len() == 1 && leaves(p).first().and_then(|l| token(l)) == Some(name))
}
