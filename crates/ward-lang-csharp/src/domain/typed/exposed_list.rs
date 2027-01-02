//! `generic-list-exposed`: a `List<T>` in the signature of a member that other assemblies can
//! reach: the type of a public or protected field or property, a return type or a parameter type.
//! Overrides and members of a type that implements an interface other than a few that declare no
//! collection member are left out, since the signature may be fixed by the interface. The type
//! must resolve to `System.Collections.Generic.List`.

use super::tree::{Member, TypeDecl, type_declarations};
use crate::domain::syntax::{child, children};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeKind, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("generic-list-exposed", (KINDS, &[FactKind::Members, FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["class_declaration", "struct_declaration", "type_"];
const LIST: &str = "System.Collections.Generic.List";
/// Interfaces whose members never take or return a list, so implementing one fixes no signature.
const NEUTRAL: [&str; 6] = ["System.IDisposable", "System.IAsyncDisposable", "System.ICloneable", "System.IEquatable", "System.IComparable", "System.Runtime.Serialization.ISerializable"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration") && d.externally_visible) {
        if !free_signatures(decl, types) {
            continue;
        }
        for member in decl.members.iter().filter(|m| reachable(m)) {
            found.extend(type_nodes(member).into_iter().filter(|t| is_list(t, types)).map(|t| t.span));
        }
    }
    found
}

/// Whether the facts of the type are known and no interface outside `NEUTRAL` shapes its members.
fn free_signatures(decl: &TypeDecl<'_>, types: &UnitTypeFacts) -> bool {
    let Some(members) = types.members_of(&decl.node.span) else { return false };
    if members.ancestor_kinds.len() != members.ancestors.len() {
        return false;
    }
    members.ancestors.iter().zip(&members.ancestor_kinds).all(|(a, kind)| *kind != TypeKind::Interface || NEUTRAL.contains(&a.name.as_str()))
}

fn reachable(member: &Member<'_>) -> bool {
    (member.mods.contains("public") || member.mods.contains("protected")) && !member.mods.contains("private") && !member.mods.contains("override")
}

/// The `type_` nodes in the signature of the member.
fn type_nodes<'a>(member: &Member<'a>) -> Vec<&'a SyntaxNode> {
    let body = member.body;
    match body.kind.as_str() {
        "field_declaration" | "property_declaration" | "indexer_declaration" => child(body, "type_").into_iter().collect(),
        "method_declaration" | "delegate_declaration" => returned(body).into_iter().chain(parameters(body)).collect(),
        "constructor_declaration" => parameters(body).collect(),
        _ => Vec::new(),
    }
}

fn returned(method: &SyntaxNode) -> Option<&SyntaxNode> {
    child(method, "return_type").and_then(|r| child(r, "type_"))
}

fn parameters(method: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    child(method, "parameter_list").into_iter().flat_map(|l| children(l, "parameter")).filter_map(|p| child(p, "type_"))
}

fn is_list(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.type_of(&node.span).is_some_and(|t| t.name == LIST && t.array_depth == 0)
}
