//! `static-local-function` and `static-anonymous-function`: a local function, a lambda or an
//! anonymous method that captures nothing, so `static` would say so. A function captures when
//! it mentions `this` or `base`, or a name that the member outside it declares (a parameter, a
//! local, a range variable or another local function, however deep) or that an instance of the
//! class has. The class must be fully known, as for `member-could-be-static`; the language
//! version must allow the modifier (C# 8 for a local function, C# 9 for the others) and an
//! unknown version reports nothing. A name declared both inside and outside counts as captured.

use super::could_be_static::instance_names;
use super::project::{CSHARP_8, CSHARP_9, built_lang_major};
use super::tree::{DEFERRED, TypeDecl, type_declarations};
use crate::domain::syntax::{child, contains, name_text, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("static-local-function", (KINDS, &[FactKind::Members], local_functions)),
    ("static-anonymous-function", (KINDS, &[FactKind::Members], anonymous_functions)),
];

pub(super) const KINDS: &[&str] = &["class_declaration", "struct_declaration"];

/// Names the compiler gives a body without a declaration in it.
const IMPLICIT: [&str; 2] = ["value", "field"];

pub(super) fn local_functions(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    scan(root, types, CSHARP_8, local_function)
}

pub(super) fn anonymous_functions(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    scan(root, types, CSHARP_9, anonymous_function)
}

/// The span to report when the node is a function of the kind that is not yet `static`.
type Candidate = fn(&SyntaxNode) -> Option<Span>;

fn local_function(node: &SyntaxNode) -> Option<Span> {
    let plain = node.kind == "local_function_declaration" && !node.children.iter().any(|c| c.kind == "local_function_modifier" && text(c) == "static");
    plain.then(|| child(node, "identifier").map_or(node.span, |n| n.span))
}

fn anonymous_function(node: &SyntaxNode) -> Option<Span> {
    let function = matches!(node.kind.as_str(), "lambda_expression" | "anonymous_method_expression");
    let marked = node.children.iter().any(|c| (c.kind == "lambda_modifier" || c.children.is_empty()) && text(c) == "static");
    let attributed = node.children.iter().any(|c| c.kind.contains("attribute"));
    (function && !marked && !attributed).then_some(node.span)
}

fn scan(root: &SyntaxNode, types: &UnitTypeFacts, version: u32, candidate: Candidate) -> Vec<Span> {
    let mut found = Vec::new();
    if built_lang_major(types) < Some(version) {
        return found;
    }
    for decl in type_declarations(root).iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration") && !d.mods.contains("partial")) {
        let Some(members) = types.members_of(&decl.node.span).filter(|m| m.unresolved_methods == 0) else { continue };
        let instance = instance_names(decl, members);
        members_of(decl, &instance, candidate, &mut found);
    }
    found
}

fn members_of(decl: &TypeDecl<'_>, instance: &BTreeSet<String>, candidate: Candidate, found: &mut Vec<Span>) {
    for member in decl.members.iter().filter(|m| m.body.kind != "type_declaration_body") {
        let mut functions = Vec::new();
        functions_in(member.body, candidate, &mut functions);
        for (function, at) in functions {
            if !captures(function, member.body, instance) {
                found.push(at);
            }
        }
    }
}

fn functions_in<'a>(node: &'a SyntaxNode, candidate: Candidate, out: &mut Vec<(&'a SyntaxNode, Span)>) {
    if let Some(at) = candidate(node) {
        out.push((node, at));
    }
    node.children.iter().for_each(|c| functions_in(c, candidate, out));
}

/// Whether `function` mentions something of the member that holds it or of an instance.
fn captures(function: &SyntaxNode, member: &SyntaxNode, instance: &BTreeSet<String>) -> bool {
    let mut outer: BTreeSet<String> = IMPLICIT.iter().map(|n| (*n).to_owned()).collect();
    declared_outside(member, &function.span, &mut outer);
    mentions_any(function, &outer, instance)
}

/// The identifiers of `node` that are not a use of a name or part of a type, outside `skip` and
/// outside the functions that do not hold it.
fn declared_outside(node: &SyntaxNode, skip: &Span, out: &mut BTreeSet<String>) {
    match node.kind.as_str() {
        _ if node.span == *skip => {}
        "simple_name" | "type_" | "namespace_or_type_name" | "attribute_name" => {}
        kind if DEFERRED.contains(&kind) && !contains(&node.span, skip) => {
            // What a sibling function declares is out of reach, but a local function's own name is not.
            out.extend(child(node, "identifier").filter(|_| kind == "local_function_declaration").map(text));
        }
        "identifier" => {
            out.insert(text(node));
        }
        _ => node.children.iter().for_each(|c| declared_outside(c, skip, out)),
    }
}

fn mentions_any(node: &SyntaxNode, outer: &BTreeSet<String>, instance: &BTreeSet<String>) -> bool {
    match node.kind.as_str() {
        "this_access" | "base_access" => true,
        "simple_name" => {
            let name = name_text(node);
            outer.contains(&name) || instance.contains(&name)
        }
        _ => node.children.iter().any(|c| mentions_any(c, outer, instance)),
    }
}
