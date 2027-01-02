//! `settable-collection-property`: a `public` or `protected` property of a visible type that holds
//! a collection of the library and has a `set` accessor, so callers can replace the collection.
//!
//! The setter has to stay when the property overrides one of its base, or implements a member of an
//! interface that declares a setter. An interface declared in the same file says whether it does;
//! for one declared elsewhere the facts only name its members, so a property of the same name is
//! left alone. A type with a base that cannot be resolved is left alone too, because that base may
//! be such an interface.

use super::library::type_of;
use super::tree::{Member, TypeDecl, type_declarations};
use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeKind, TypeMembers, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("settable-collection-property", (KINDS, &[FactKind::Type, FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["class_declaration", "struct_declaration", "record_declaration", "interface_declaration", "type_"];

const COLLECTIONS: [&str; 15] = [
    "System.Collections.Generic.List",
    "System.Collections.Generic.Dictionary",
    "System.Collections.Generic.HashSet",
    "System.Collections.Generic.SortedSet",
    "System.Collections.Generic.Queue",
    "System.Collections.Generic.Stack",
    "System.Collections.ObjectModel.Collection",
    "System.Collections.ObjectModel.ObservableCollection",
    "System.Collections.Generic.IList",
    "System.Collections.Generic.ICollection",
    "System.Collections.Generic.IDictionary",
    "System.Collections.Generic.ISet",
    "System.Collections.Generic.SortedDictionary",
    "System.Collections.Generic.SortedList",
    "System.Collections.Generic.LinkedList",
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let declared = type_declarations(root);
    let private: Vec<Span> = declared.iter().filter(|d| d.mods.contains("private")).map(|d| d.node.span).collect();
    declared
        .iter()
        .filter(|d| d.externally_visible && !private.iter().any(|outer| contains(*outer, d.node.span)))
        .flat_map(|d| d.members.iter().filter(|m| is_replaceable(d, m, &declared, types)).map(|m| m.declaration.span))
        .collect()
}

fn contains(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// Whether the member is a visible collection property whose setter the type could drop.
fn is_replaceable(owner: &TypeDecl<'_>, member: &Member<'_>, declared: &[TypeDecl<'_>], types: &UnitTypeFacts) -> bool {
    let mods = &member.mods;
    let visible = (mods.contains("public") || mods.contains("protected")) && !mods.contains("private");
    visible
        && !mods.contains("override")
        && member.body.kind == "property_declaration"
        && has_plain_setter(member.body)
        && holds_a_collection(member.body, types)
        && !required_by_a_base(owner, member.body, declared, types)
}

/// Whether the property has a `set` accessor with no modifier of its own.
fn has_plain_setter(property: &SyntaxNode) -> bool {
    child(property, "property_body").is_some_and(|body| {
        children(body, "accessor_declaration").any(|accessor| accessor.children.first().is_some_and(|first| first.kind == "accessor_keyword" && text(first) == "set"))
    })
}

fn holds_a_collection(property: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let ty = child(property, "type_").and_then(|written| type_of(types, written));
    ty.is_some_and(|t| t.array_depth == 0 && !t.arguments.is_empty() && COLLECTIONS.contains(&t.name.as_str()))
}

/// Whether a base of `owner` may require the setter: one that cannot be read, or an interface that
/// declares it or may.
fn required_by_a_base(owner: &TypeDecl<'_>, property: &SyntaxNode, declared: &[TypeDecl<'_>], types: &UnitTypeFacts) -> bool {
    let Some(members) = types.members_of(&owner.node.span) else { return true };
    let name = property_name(property);
    if !members.inherited_fields.iter().any(|field| field.name == name) {
        return false;
    }
    match interfaces_of(members, declared) {
        Some(interfaces) => interfaces.iter().any(|interface| declares_setter(interface, &name)),
        None => true,
    }
}

fn property_name(property: &SyntaxNode) -> String {
    child(property, "member_name").map(text).unwrap_or_default()
}

/// The declarations of the interfaces `members` inherits, when the file holds every one.
fn interfaces_of<'d, 'a>(members: &TypeMembers, declared: &'d [TypeDecl<'a>]) -> Option<Vec<&'d TypeDecl<'a>>> {
    if members.ancestor_kinds.len() != members.ancestors.len() {
        return None;
    }
    members
        .ancestors
        .iter()
        .zip(&members.ancestor_kinds)
        .filter(|(_, kind)| **kind == TypeKind::Interface)
        .map(|(ancestor, _)| {
            let simple = ancestor.name.rsplit('.').next().unwrap_or_default();
            declared.iter().find(|d| d.node.kind == "interface_declaration" && name_text(d.node) == simple)
        })
        .collect()
}

fn declares_setter(interface: &TypeDecl<'_>, name: &str) -> bool {
    interface.members.iter().any(|m| m.body.kind == "property_declaration" && property_name(m.body) == name && has_plain_setter(m.body))
}
