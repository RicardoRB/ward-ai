//! `certificate-added-to-root-store`: `Add` or `AddRange` called on an `X509Store` that was created
//! for the `Root` store in the same method, either through a local variable or straight on the
//! created store. The store must resolve to `X509Store` through the type facts, so a method of
//! another type that is also called `Add` is never reported.
//!
//! `certificate-flows-to-root-store` is the same check for a store whose name is not written in the
//! call: the first argument is a local that the body gives `StoreName.Root` (or `"Root"`) in some
//! assignment, so the store may be the root store on some path.

use super::scope_values::{assigned_values, value_of};
use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("certificate-added-to-root-store", (&["primary_expression", "simple_name", "object_creation_expression"], &[FactKind::Type], find)),
    ("certificate-flows-to-root-store", (&["primary_expression", "simple_name", "object_creation_expression"], &[FactKind::Type], find_through_local)),
];

const STORE: &str = "System.Security.Cryptography.X509Certificates.X509Store";

/// The nodes that start a body of their own, which a method is analysed without.
const SCOPES: [&str; 4] = ["method_declaration", "constructor_declaration", "accessor_declaration", "local_function_declaration"];

/// How the name of the store is told: written in the call, or held by a local that may be given the root name.
#[derive(Clone, Copy)]
pub(super) enum Name {
    Written,
    ThroughLocal,
}

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    run(root, types, Name::Written)
}

pub(super) fn find_through_local(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    run(root, types, Name::ThroughLocal)
}

fn run(root: &SyntaxNode, types: &UnitTypeFacts, name: Name) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, name, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, name: Name, found: &mut Vec<Span>) {
    if SCOPES.contains(&node.kind.as_str()) {
        let rooted = rooted_names(node, name);
        let mut roots = Vec::new();
        root_stores(node, types, rooted.as_deref(), &mut roots);
        adds(node, types, rooted.as_deref(), &roots, found);
    }
    node.children.iter().for_each(|c| visit(c, types, name, found));
}

/// The locals of `scope` that are given the root name, when the name is told through a local.
fn rooted_names(scope: &SyntaxNode, name: Name) -> Option<Vec<String>> {
    matches!(name, Name::ThroughLocal).then(|| assigned_values(scope).into_iter().filter(|(_, values)| values.iter().any(|value| names_root(&text(value_of(value))))).map(|(local, _)| local).collect())
}

/// The names of the locals of `scope` that hold a store created for the root store.
fn root_stores(node: &SyntaxNode, types: &UnitTypeFacts, rooted: Option<&[String]>, names: &mut Vec<String>) {
    if node.kind == "local_variable_declarator"
        && let Some(initializer) = child(node, "local_variable_initializer")
        && creates_root_store(initializer, types, rooted)
    {
        names.push(name_text(node));
    }
    node.children.iter().filter(|c| !SCOPES.contains(&c.kind.as_str())).for_each(|c| root_stores(c, types, rooted, names));
}

/// Whether `node`, once the wrappers are stripped, is `new X509Store(<root>, ...)` of a known type.
fn creates_root_store(node: &SyntaxNode, types: &UnitTypeFacts, rooted: Option<&[String]>) -> bool {
    match node.children.as_slice() {
        [only] if only.kind != "object_creation_expression" => creates_root_store(only, types, rooted),
        [only] => root_creation(only, types, rooted),
        _ => node.kind == "object_creation_expression" && root_creation(node, types, rooted),
    }
}

fn root_creation(creation: &SyntaxNode, types: &UnitTypeFacts, rooted: Option<&[String]>) -> bool {
    let first = child(creation, "argument_list").and_then(|list| children(list, "argument").next());
    let names_store = |argument: &SyntaxNode| match rooted {
        None => names_root(&text(argument)),
        Some(locals) => locals.contains(&text(argument)),
    };
    types.type_of(&creation.span).is_some_and(|t| t.name == STORE && t.array_depth == 0) && first.is_some_and(names_store)
}

fn names_root(argument: &str) -> bool {
    argument == "\"Root\"" || argument.strip_suffix("StoreName.Root").is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

fn adds(node: &SyntaxNode, types: &UnitTypeFacts, rooted: Option<&[String]>, roots: &[String], found: &mut Vec<Span>) {
    if node.kind == "primary_expression" && adds_to_root(node, types, rooted, roots) {
        found.push(node.span);
    }
    node.children.iter().filter(|c| !SCOPES.contains(&c.kind.as_str())).for_each(|c| adds(c, types, rooted, roots, found));
}

fn adds_to_root(call: &SyntaxNode, types: &UnitTypeFacts, rooted: Option<&[String]>, roots: &[String]) -> bool {
    let [callee, open, ..] = call.children.as_slice() else { return false };
    let [receiver, dot, name] = callee.children.as_slice() else { return false };
    if text(open) != "(" || text(dot) != "." || !matches!(text(name).as_str(), "Add" | "AddRange") {
        return false;
    }
    let known = types.type_of(&receiver.span).is_some_and(|t| t.name == STORE && t.array_depth == 0);
    known && (roots.contains(&text(receiver)) || creates_root_store(receiver, types, rooted))
}
