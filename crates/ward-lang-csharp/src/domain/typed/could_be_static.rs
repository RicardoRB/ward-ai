//! `member-could-be-static`: a method of a class that touches no instance member. The class must
//! be fully known (every base is declared in the project or listed in the library table), not
//! partial, and the method must be one that cannot be an override or an implicit interface
//! implementation. Only methods are read, not properties.
//!
//! A name used on its own that is also the name of an instance member of the class, or of what it
//! inherits, counts as a use, as does `this`, `base`, and any nested construct that names one.

use super::tree::{Member, TypeDecl, type_declarations};
use crate::domain::syntax::{child, children, name_text, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeMembers, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("member-could-be-static", (&["class_declaration"], &[FactKind::Members], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| d.node.kind == "class_declaration" && !d.mods.contains("static") && !d.mods.contains("partial")) {
        let Some(members) = types.members_of(&decl.node.span).filter(|m| m.unresolved_methods == 0) else { continue };
        let instance = instance_names(decl, members);
        let implements = members.ancestors.iter().any(|a| looks_like_interface(&a.name));
        for method in decl.members.iter().filter(|m| candidate(m, implements)) {
            if !uses_instance(method.body, &instance) {
                found.push(child(method.body, "member_name").map_or(method.body.span, |n| n.span));
            }
        }
    }
    found
}

/// `IName`, as the .NET naming guidelines write an interface.
fn looks_like_interface(full: &str) -> bool {
    let name = full.split(['`', '<']).next().unwrap_or(full).rsplit('.').next().unwrap_or(full);
    name.len() > 1 && name.starts_with('I') && name[1..].starts_with(|c: char| c.is_uppercase())
}

/// A method with a body of statements, that nothing outside its text can make instance-bound.
fn candidate(member: &Member<'_>, implements: bool) -> bool {
    let body = member.body;
    if body.kind != "method_declaration" || member.attributed {
        return false;
    }
    let blocked = ["static", "virtual", "override", "abstract", "extern", "new", "partial", "unsafe"];
    if blocked.iter().any(|m| member.mods.contains(*m)) || (implements && member.mods.contains("public")) {
        return false;
    }
    let Some(name) = child(body, "member_name") else { return false };
    if children(name, "identifier").count() != 1 || text(name) == "Main" || event_handler(body) {
        return false;
    }
    let Some(method_body) = child(body, "method_body") else { return false };
    match child(method_body, "block") {
        Some(block) => has_real_statement(block),
        None => child(method_body, "expression").is_some_and(|e| !text(e).starts_with("throw")),
    }
}

/// A body that is not empty and not only a `throw`.
fn has_real_statement(block: &SyntaxNode) -> bool {
    let Some(list) = child(block, "statement_list") else { return false };
    let statements: Vec<&SyntaxNode> = children(list, "statement").collect();
    !(statements.len() == 1 && text(statements[0]).starts_with("throw"))
}

/// `(object sender, SomethingEventArgs e)`.
fn event_handler(method: &SyntaxNode) -> bool {
    let Some(list) = child(method, "parameter_list") else { return false };
    let parameters: Vec<&SyntaxNode> = children(list, "parameter").collect();
    parameters.len() == 2 && child(parameters[1], "type_").is_some_and(|t| text(t).ends_with("EventArgs") || text(t) == "EventArgs")
}

/// The names of what an instance of the class has: its primary-constructor parameters, its own non-static members and the inherited ones.
pub(super) fn instance_names(decl: &TypeDecl<'_>, members: &TypeMembers) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for member in decl.members.iter().filter(|m| !m.mods.contains("static") && !m.mods.contains("const")) {
        names.extend(declared_names(member.body));
    }
    let primary = child(decl.node, "primary_parameters").and_then(|p| child(p, "parameter_list"));
    names.extend(primary.into_iter().flat_map(|list| children(list, "parameter")).map(name_text));
    names.extend(members.inherited_methods.iter().filter(|m| !m.is_static).map(|m| m.name.clone()));
    names.extend(members.inherited_fields.iter().filter(|f| !f.is_static).map(|f| f.name.clone()));
    names
}

fn declared_names(body: &SyntaxNode) -> Vec<String> {
    let mut names: Vec<String> = child(body, "member_name").map(|n| vec![name_text(n)]).unwrap_or_default();
    for list in body.children.iter().filter(|c| c.kind.ends_with("_declarators")) {
        names.extend(list.children.iter().filter_map(|d| child(d, "identifier").map(text)));
    }
    names
}

/// Whether `this`, `base`, or an unqualified name of an instance member occurs in `node`.
fn uses_instance(node: &SyntaxNode, instance: &BTreeSet<String>) -> bool {
    match node.kind.as_str() {
        "this_access" | "base_access" => true,
        "simple_name" => instance.contains(&name_text(node)),
        _ => node.children.iter().any(|c| uses_instance(c, instance)),
    }
}
