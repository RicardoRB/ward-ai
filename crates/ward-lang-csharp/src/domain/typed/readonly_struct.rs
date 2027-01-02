//! `struct-or-member-could-be-readonly`: a struct that changes nothing after construction, and a
//! member of another struct that provably changes nothing.
//!
//! A struct can be `readonly` when every instance field is `readonly`, no instance property has a
//! `set` accessor, no instance event or primary constructor parameter exists, nothing assigns
//! `this`, and it holds at least one instance field or property. A member of a struct that is
//! not so can be `readonly` when its body (an expression body, a block, or the `get` of a
//! property that is not automatic) assigns nothing, steps nothing, calls nothing, passes nothing
//! by reference and holds no lambda or local function. Members are read from C# 8, structs from
//! C# 7.2; an unknown language version reports nothing.

use super::project::{CSHARP_8, lang_major};
use super::tree::{DEFERRED, Member, TypeDecl, type_declarations};
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("struct-or-member-could-be-readonly", (KINDS, &[FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["struct_declaration"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let Some(version) = lang_major(types) else { return Vec::new() };
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| d.node.kind == "struct_declaration" && !d.mods.contains("readonly") && !d.mods.contains("partial")) {
        if version >= CSHARP_8 && whole_struct(decl) {
            found.push(decl.name_span());
        } else if version >= CSHARP_8 {
            found.extend(decl.members.iter().filter(|m| member_could_be_readonly(m)).map(|m| child(m.body, "member_name").map_or(m.body.span, |n| n.span)));
        }
    }
    found
}

/// Whether the struct changes nothing after construction, with at least one instance value.
fn whole_struct(decl: &TypeDecl<'_>) -> bool {
    let mut values = 0;
    for member in &decl.members {
        let instance = !member.mods.contains("static") && !member.mods.contains("const");
        let fine = match member.body.kind.as_str() {
            "field_declaration" => !instance || member.mods.contains("readonly"),
            "property_declaration" | "indexer_declaration" => !instance || !has_accessor(member.body, "set"),
            "event_declaration" => !instance,
            "constant_declaration" | "constructor_declaration" | "method_declaration" | "operator_declaration" | "type_declaration_body" => true,
            _ => false,
        };
        if !fine || assigns_this(member.body) {
            return false;
        }
        values += usize::from(instance && matches!(member.body.kind.as_str(), "field_declaration" | "property_declaration"));
    }
    child(decl.node, "primary_parameters").is_none() && values > 0
}

fn has_accessor(member: &SyntaxNode, keyword: &str) -> bool {
    let Some(body) = child(member, "property_body") else { return false };
    children(body, "accessor_declaration").filter_map(|a| child(a, "accessor_keyword")).any(|k| text(k) == keyword)
}

fn assigns_this(node: &SyntaxNode) -> bool {
    let assigned = matches!(node.children.as_slice(), [target, op, ..] if op.kind == "assignment_operator" && text(target) == "this");
    assigned || node.children.iter().any(assigns_this)
}

/// A method or a property that is not yet `readonly` and whose body changes nothing.
fn member_could_be_readonly(member: &Member<'_>) -> bool {
    let blocked = ["static", "readonly", "abstract", "extern", "partial", "async", "unsafe"];
    if blocked.iter().any(|m| member.mods.contains(*m)) {
        return false;
    }
    match member.body.kind.as_str() {
        "method_declaration" => child(member.body, "method_body").is_some_and(inert),
        "property_declaration" => child(member.body, "property_body").is_some_and(inert_property),
        _ => false,
    }
}

/// A property whose body is an expression, or whose accessors are all `get` with a body.
fn inert_property(body: &SyntaxNode) -> bool {
    let accessors: Vec<&SyntaxNode> = children(body, "accessor_declaration").collect();
    if accessors.is_empty() {
        return body.children.first().is_some_and(|c| text(c) == "=>") && inert(body);
    }
    accessors.iter().all(|a| child(a, "accessor_keyword").is_some_and(|k| text(k) == "get") && child(a, "accessor_body").is_some_and(|b| text(b) != ";" && inert(b)))
}

/// Whether nothing under `node` changes state: no assignment, step, call, reference argument,
/// iterator, await, lambda or local function.
fn inert(node: &SyntaxNode) -> bool {
    let call = node.kind == "primary_expression" && node.children.get(1).is_some_and(|c| text(c) == "(");
    let token = node.children.is_empty() && matches!(text(node).as_str(), "++" | "--" | "ref" | "out" | "in" | "await" | "yield" | "stackalloc" | "fixed" | "unsafe");
    !(call || token || node.kind == "assignment_operator" || DEFERRED.contains(&node.kind.as_str()) || node.kind == "fixed_statement") && node.children.iter().all(inert)
}
