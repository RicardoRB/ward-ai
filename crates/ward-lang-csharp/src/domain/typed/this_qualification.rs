//! `member-access-this-qualification`: `this.Member` where the name alone would reach the same
//! member. The name must appear in the enclosing member of the file only as a member access
//! (`something.Name`), so no local, parameter, lambda parameter or other declaration of that
//! name can take its place; the access must resolve to an instance member of a type rather than
//! to an extension, and a name the header of the type holds, such as a primary constructor
//! parameter, is left alone.

use super::library::type_of;
use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("member-access-this-qualification", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = &["primary_expression"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    scopes(root, &[], types, &mut found);
    found
}

/// Walks the tree with the names that the types above declare as parameters of a primary constructor.
fn scopes(node: &SyntaxNode, primary: &[String], types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "member_body" && child(node, "type_declaration_body").is_none() {
        let mut names = Vec::new();
        bare_names(node, false, &mut names);
        accesses(node, &names, primary, types, found);
        return;
    }
    let own: Vec<String>;
    let primary = if matches!(node.kind.as_str(), "class_declaration" | "struct_declaration" | "record_declaration") {
        own = primary.iter().cloned().chain(node.children.iter().filter(|c| !c.kind.ends_with("_body")).flat_map(identifiers)).collect();
        &own[..]
    } else {
        primary
    };
    node.children.iter().for_each(|c| scopes(c, primary, types, found));
}

fn identifiers(node: &SyntaxNode) -> Vec<String> {
    let mut out = Vec::new();
    collect_identifiers(node, &mut out);
    out
}

fn collect_identifiers(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.kind == "identifier" {
        out.push(text(node));
    }
    node.children.iter().for_each(|c| collect_identifiers(c, out));
}

/// The identifiers under `node` that are not the member name of a `receiver.Name` access.
fn bare_names(node: &SyntaxNode, after_dot: bool, out: &mut Vec<String>) {
    if node.kind == "identifier" && !after_dot {
        out.push(text(node));
    }
    let mut dot = false;
    for c in &node.children {
        let member_name = dot && c.kind == "identifier";
        bare_names(c, member_name, out);
        dot = c.children.is_empty() && text(c) == ".";
    }
}

fn accesses(node: &SyntaxNode, bare: &[String], primary: &[String], types: &UnitTypeFacts, found: &mut Vec<Span>) {
    let free = |name: &String| !bare.contains(name) && !primary.contains(name);
    let called = node.children.first().filter(|callee| node.children.get(1).is_some_and(|open| text(open) == "(") && this_member(callee).is_some());
    if let Some(callee) = called {
        if this_member(callee).as_ref().is_some_and(free) && types.call_target(&node.span).is_some_and(|t| !t.is_static) {
            found.push(callee.span);
        }
        node.children.iter().skip(1).for_each(|c| accesses(c, bare, primary, types, found));
        return;
    }
    if this_member(node).as_ref().is_some_and(free) && type_of(types, node).is_some() {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| accesses(c, bare, primary, types, found));
}

/// The name of `this.Name`, when `node` is exactly that access.
fn this_member(node: &SyntaxNode) -> Option<String> {
    let [receiver, dot, name] = node.children.as_slice() else { return None };
    (node.kind == "primary_expression" && receiver.kind == "primary_expression" && text(dot) == "." && name.kind == "identifier" && text(receiver) == "this").then(|| text(name))
}
