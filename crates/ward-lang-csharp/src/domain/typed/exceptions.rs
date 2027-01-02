//! `exception-in-unexpected-member`: a `throw new T(...)` in a member that callers do not expect
//! to throw: a property getter or an event accessor (a few exception types are allowed there),
//! `Equals`, `GetHashCode`, `ToString`, `Dispose()`, a finalizer, a static constructor, an
//! equality operator or an implicit conversion. A throw inside a `try` that has a `catch`, or in
//! a closure, is left out, and the thrown type and its bases must be known.

use super::tree::{DEFERRED, Member, type_declarations};
use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("exception-in-unexpected-member", (KINDS, &[FactKind::Type, FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["class_declaration", "struct_declaration", "type_"];
const NO_EXCEPTION: &[&str] = &[];
const GETTER: &[&str] = &["System.InvalidOperationException", "System.NotSupportedException"];
const INDEXER_GETTER: &[&str] = &["System.InvalidOperationException", "System.NotSupportedException", "System.ArgumentException", "System.Collections.Generic.KeyNotFoundException"];
const EVENT: &[&str] = &["System.InvalidOperationException", "System.NotSupportedException", "System.ArgumentException"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration")) {
        for member in &decl.members {
            for (body, allowed) in guarded_bodies(member) {
                found.extend(throws(body).into_iter().filter(|t| disallowed(t, allowed, types)).map(|t| t.span));
            }
        }
    }
    found
}

/// The bodies of a member that must not throw, each with the exception types it may throw.
fn guarded_bodies<'a>(member: &Member<'a>) -> Vec<(&'a SyntaxNode, &'static [&'static str])> {
    let body = member.body;
    let name = child(body, "member_name").map(name_text).unwrap_or_default();
    let parameters = child(body, "parameter_list").map_or(0, |l| children(l, "parameter").count());
    match body.kind.as_str() {
        "method_declaration" if matches!((name.as_str(), parameters), ("Equals", 1) | ("GetHashCode" | "ToString" | "Dispose", 0)) => vec![(body, NO_EXCEPTION)],
        "finalizer_declaration" => vec![(body, NO_EXCEPTION)],
        "constructor_declaration" if member.mods.contains("static") => vec![(body, NO_EXCEPTION)],
        "operator_declaration" if guarded_operator(body) => vec![(body, NO_EXCEPTION)],
        "property_declaration" | "indexer_declaration" | "event_declaration" => accessors(body),
        _ => Vec::new(),
    }
}

fn guarded_operator(operator: &SyntaxNode) -> bool {
    child(operator, "overloadable_operator").is_some_and(|o| matches!(text(o).as_str(), "==" | "!=")) || operator.children.iter().any(|c| c.kind == "'implicit'")
}

fn accessors(member: &SyntaxNode) -> Vec<(&SyntaxNode, &'static [&'static str])> {
    let mut found = Vec::new();
    collect_accessors(member, member.kind == "indexer_declaration", &mut found);
    // `Name => value;` has no accessor: its expression is the getter.
    if found.is_empty() && member.kind != "event_declaration" && !has_accessor(member) {
        found.push((member, if member.kind == "indexer_declaration" { INDEXER_GETTER } else { GETTER }));
    }
    found
}

fn has_accessor(node: &SyntaxNode) -> bool {
    node.kind == "accessor_declaration" || node.children.iter().any(has_accessor)
}

fn collect_accessors<'a>(node: &'a SyntaxNode, indexer: bool, found: &mut Vec<(&'a SyntaxNode, &'static [&'static str])>) {
    if node.kind == "accessor_declaration" {
        let keyword = child(node, "accessor_keyword").map(text).unwrap_or_default();
        match keyword.as_str() {
            "get" => found.push((node, if indexer { INDEXER_GETTER } else { GETTER })),
            "add" | "remove" => found.push((node, EVENT)),
            _ => {}
        }
        return;
    }
    node.children.iter().for_each(|c| collect_accessors(c, indexer, found));
}

/// The `throw` expressions of a body that run when the body does: not those of a closure, nor of the guarded block of a `try` that catches.
fn throws(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_throws(node, &mut found);
    found
}

fn collect_throws<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if DEFERRED.contains(&node.kind.as_str()) {
        return;
    }
    if node.kind == "operator_expression" && node.children.len() == 2 && node.children[0].kind == "'throw'" {
        found.push(node);
    }
    let catches = node.kind == "try_statement" && child(node, "catch_clauses").is_some();
    for c in node.children.iter().filter(|c| !(catches && c.kind == "block" && std::ptr::eq(*c, first_block(node)))) {
        collect_throws(c, found);
    }
}

fn first_block(try_statement: &SyntaxNode) -> &SyntaxNode {
    child(try_statement, "block").unwrap_or(try_statement)
}

/// Whether the throw makes `new T(...)` where `T` is known and neither `T` nor a base is allowed.
fn disallowed(throw: &SyntaxNode, allowed: &[&str], types: &UnitTypeFacts) -> bool {
    let Some(creation) = crate::domain::syntax::sole_descendant(&throw.children[1], "object_creation_expression") else { return false };
    let Some(ty) = child(creation, "type_") else { return false };
    let Some(thrown) = types.type_of(&ty.span) else { return false };
    if allowed.contains(&thrown.name.as_str()) {
        return false;
    }
    types.members_of(&ty.span).is_some_and(|m| !m.ancestors.iter().any(|a| allowed.contains(&a.name.as_str())))
}
