//! `certificate-added-to-root-store`: `Add` or `AddRange` called on an `X509Store` that was created
//! for the `Root` store in the same method, either through a local variable or straight on the
//! created store. The store must resolve to `X509Store` through the type facts, so a method of
//! another type that is also called `Add` is never reported.

use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;

const STORE: &str = "System.Security.Cryptography.X509Certificates.X509Store";

/// The nodes that start a body of their own, which a method is analysed without.
const SCOPES: [&str; 4] = ["method_declaration", "constructor_declaration", "accessor_declaration", "local_function_declaration"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if SCOPES.contains(&node.kind.as_str()) {
        let mut roots = Vec::new();
        root_stores(node, types, &mut roots);
        adds(node, types, &roots, found);
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

/// The names of the locals of `scope` that hold a store created for the root store.
fn root_stores(node: &SyntaxNode, types: &UnitTypeFacts, names: &mut Vec<String>) {
    if node.kind == "local_variable_declarator"
        && let Some(initializer) = child(node, "local_variable_initializer")
        && creates_root_store(initializer, types)
    {
        names.push(name_text(node));
    }
    node.children.iter().filter(|c| !SCOPES.contains(&c.kind.as_str())).for_each(|c| root_stores(c, types, names));
}

/// Whether `node`, once the wrappers are stripped, is `new X509Store(<root>, ...)` of a known type.
fn creates_root_store(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    match node.children.as_slice() {
        [only] if only.kind != "object_creation_expression" => creates_root_store(only, types),
        [only] => root_creation(only, types),
        _ => node.kind == "object_creation_expression" && root_creation(node, types),
    }
}

fn root_creation(creation: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let first = child(creation, "argument_list").and_then(|list| children(list, "argument").next());
    types.type_of(&creation.span).is_some_and(|t| t.name == STORE && t.array_depth == 0) && first.is_some_and(|argument| names_root(&text(argument)))
}

fn names_root(argument: &str) -> bool {
    argument == "\"Root\"" || argument.strip_suffix("StoreName.Root").is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

fn adds(node: &SyntaxNode, types: &UnitTypeFacts, roots: &[String], found: &mut Vec<Span>) {
    if node.kind == "primary_expression" && adds_to_root(node, types, roots) {
        found.push(node.span);
    }
    node.children.iter().filter(|c| !SCOPES.contains(&c.kind.as_str())).for_each(|c| adds(c, types, roots, found));
}

fn adds_to_root(call: &SyntaxNode, types: &UnitTypeFacts, roots: &[String]) -> bool {
    let [callee, open, ..] = call.children.as_slice() else { return false };
    let [receiver, dot, name] = callee.children.as_slice() else { return false };
    if text(open) != "(" || text(dot) != "." || !matches!(text(name).as_str(), "Add" | "AddRange") {
        return false;
    }
    let known = types.type_of(&receiver.span).is_some_and(|t| t.name == STORE && t.array_depth == 0);
    known && (roots.contains(&text(receiver)) || creates_root_store(receiver, types))
}
