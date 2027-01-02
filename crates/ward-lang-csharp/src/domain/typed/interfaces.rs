//! The rules on the interfaces a type implements: a type that sorts itself but declares no
//! ordering operators (`comparable-operators-missing`, for a type that lists `IComparable` itself) and a collection that is only
//! non-generic (`non-generic-collection-type`). The ancestors must be known, and a type with a
//! library base class other than `object` is left out because the table does not list it whole.

use super::tree::{TypeDecl, has_ancestor, type_declarations};
use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeKind, TypeMembers, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("comparable-operators-missing", (&["class_declaration", "struct_declaration"], &[FactKind::Shape, FactKind::Members], comparable_operators_missing)),
    ("non-generic-collection-type", (&["class_declaration", "struct_declaration"], &[FactKind::Members], non_generic_collection)),
];

const ORDERING: [&str; 4] = ["<", ">", "<=", ">="];

/// The externally visible classes and structs with the members the facts give them, whose base
/// classes are `object` or declared by the project.
fn candidates<'a>(root: &'a SyntaxNode, types: &'a UnitTypeFacts) -> impl Iterator<Item = (TypeDecl<'a>, &'a TypeMembers)> {
    type_declarations(root)
        .into_iter()
        .filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration") && d.externally_visible && !d.mods.contains("static"))
        .filter_map(|d| types.members_of(&d.node.span).map(|m| (d, m)))
        .filter(|(_, m)| m.ancestors.iter().zip(&m.ancestor_kinds).all(|(a, k)| *k != TypeKind::Class || a.name == "System.Object" || !a.name.starts_with("System.")))
}

pub(super) fn comparable_operators_missing(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    candidates(root, types)
        .filter(|(d, _)| !d.mods.contains("abstract") && !declares_all_orderings(d) && types.shape_of(&d.node.span).is_some_and(|s| s.supertypes.iter().any(|t| t.name == "System.IComparable")))
        .map(|(d, _)| d.name_span())
        .collect()
}

fn declares_all_orderings(decl: &TypeDecl<'_>) -> bool {
    let declared: Vec<String> = decl.members.iter().filter(|m| m.body.kind == "operator_declaration").filter_map(|m| child(m.body, "overloadable_operator").map(text)).collect();
    ORDERING.iter().all(|op| declared.iter().any(|d| d == op))
}

pub(super) fn non_generic_collection(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    candidates(root, types)
        .filter(|(_, m)| has_ancestor(m, "System.Collections.IEnumerable") && !has_ancestor(m, "System.Collections.Generic.IEnumerable") && !has_ancestor(m, "System.Collections.IDictionary"))
        .map(|(d, _)| d.name_span())
        .collect()
}
