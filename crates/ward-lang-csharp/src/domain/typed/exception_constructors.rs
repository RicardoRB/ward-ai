//! `exception-standard-constructors-missing`: an externally visible exception class lacks one of
//! the three constructors callers expect: none, `(string)` and `(string, Exception)`. A class with
//! a primary constructor, or whose ancestors are not all known, is left out.

use super::tree::{TypeDecl, has_ancestor, type_declarations};
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("exception-standard-constructors-missing", (&["class_declaration"], &[FactKind::Members], find)),
];

const STRING: [&str; 3] = ["string", "String", "System.String"];
const EXCEPTION: [&str; 2] = ["Exception", "System.Exception"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    type_declarations(root)
        .iter()
        .filter(|d| d.node.kind == "class_declaration" && d.externally_visible && !d.mods.contains("static") && child(d.node, "parameter_list").is_none())
        .filter(|d| types.members_of(&d.node.span).is_some_and(|m| has_ancestor(m, "System.Exception")))
        .filter(|d| !has_all(d))
        .map(TypeDecl::name_span)
        .collect()
}

/// Whether the class declares the three constructors, or the default one with no other declared.
/// Their access is not asked: a class may restrict who makes its exceptions.
fn has_all(decl: &TypeDecl<'_>) -> bool {
    let shapes: Vec<Vec<String>> = decl
        .members
        .iter()
        .filter(|m| m.body.kind == "constructor_declaration" && !m.mods.contains("static"))
        .map(|m| parameter_types(m.body))
        .collect();
    let any_declared = decl.members.iter().any(|m| m.body.kind == "constructor_declaration" && !m.mods.contains("static"));
    let takes = |wanted: &[&[&str]]| shapes.iter().any(|s| s.len() == wanted.len() && s.iter().zip(wanted).all(|(written, names)| names.contains(&written.as_str())));
    (!any_declared || shapes.iter().any(Vec::is_empty)) && takes(&[&STRING]) && takes(&[&STRING, &EXCEPTION])
}

/// The written type of each parameter of a constructor, without a nullable mark.
fn parameter_types(constructor: &SyntaxNode) -> Vec<String> {
    child(constructor, "parameter_list").map_or_else(Vec::new, |list| children(list, "parameter").filter_map(|p| child(p, "type_")).map(|t| text(t).trim_end_matches('?').to_owned()).collect())
}
