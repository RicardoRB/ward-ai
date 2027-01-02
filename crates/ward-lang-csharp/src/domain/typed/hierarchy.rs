//! The rules on the base class of a class: a deep chain of base classes
//! (`excessive-inheritance-depth`), a non-public exception that derives straight from a general
//! exception type (`exception-type-not-public`) and a class that extends one of the base types
//! the library discourages (`discouraged-base-type`). The base chain must be known.

use super::tree::{TypeDecl, type_declarations};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeKind, TypeMembers, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("excessive-inheritance-depth", (&["class_declaration"], &[FactKind::Members], excessive_depth)),
    ("exception-type-not-public", (&["class_declaration"], &[FactKind::Members], exception_not_public)),
    ("discouraged-base-type", (&["class_declaration"], &[FactKind::Members], discouraged_base)),
];

/// How many base classes outside `System` a class may have before it is too deep.
const MAX_BASES: usize = 4;
const GENERAL_EXCEPTIONS: [&str; 3] = ["System.Exception", "System.SystemException", "System.ApplicationException"];
/// The base types whose use as a base is discouraged; the table of the library lists these.
const DISCOURAGED: [&str; 4] = ["System.ApplicationException", "System.Xml.XmlDocument", "System.Xml.XmlNode", "System.Xml.XmlLinkedNode"];

/// The classes of the tree with the members the facts give them.
fn classes<'a>(root: &'a SyntaxNode, types: &'a UnitTypeFacts) -> impl Iterator<Item = (TypeDecl<'a>, &'a TypeMembers)> {
    type_declarations(root).into_iter().filter(|d| d.node.kind == "class_declaration").filter_map(|d| types.members_of(&d.node.span).map(|m| (d, m)))
}

pub(super) fn excessive_depth(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    classes(root, types).filter(|(_, m)| own_bases(m) > MAX_BASES).map(|(d, _)| d.name_span()).collect()
}

/// The base classes that are not library types of `System`.
fn own_bases(members: &TypeMembers) -> usize {
    members.ancestors.iter().zip(&members.ancestor_kinds).filter(|(a, k)| **k == TypeKind::Class && !a.name.starts_with("System.")).count()
}

pub(super) fn exception_not_public(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let general = |m: &TypeMembers| m.base_class.as_ref().is_some_and(|b| GENERAL_EXCEPTIONS.contains(&b.name.as_str()));
    classes(root, types).filter(|(d, m)| !d.externally_visible && general(m)).map(|(d, _)| d.name_span()).collect()
}

pub(super) fn discouraged_base(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let discouraged = |m: &TypeMembers| m.base_class.as_ref().is_some_and(|b| DISCOURAGED.contains(&b.name.as_str()));
    classes(root, types).filter(|(d, m)| d.externally_visible && discouraged(m)).map(|(d, _)| d.name_span()).collect()
}
