//! `identifier-incorrect-suffix`: an externally visible type whose name ends in a suffix that is
//! reserved for one kind of type. `Exception`, `Attribute` and `Stream` belong to types derived
//! from the library type of that name; `Delegate`, `Enum` and `Impl` belong to no type; `Flag` and
//! `Flags` do not belong to an enum. A type that the type facts do not know reports nothing.

use super::tree::{TypeDecl, type_declarations};
use crate::domain::syntax::child;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("identifier-incorrect-suffix", (&["class_declaration", "struct_declaration", "interface_declaration", "enum_declaration", "record_declaration", "delegate_declaration"], &[FactKind::Members], find)),
];

/// A suffix and the library type that a type with it must derive from.
const DERIVED: [(&str, &str); 3] = [("Exception", "System.Exception"), ("Attribute", "System.Attribute"), ("Stream", "System.IO.Stream")];
const FORBIDDEN: [&str; 3] = ["Delegate", "Enum", "Impl"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| d.externally_visible) {
        if wrong_suffix(decl, types) {
            found.push(child(decl.node, "identifier").map_or(decl.node.span, |n| n.span));
        }
    }
    found
}

fn wrong_suffix(decl: &TypeDecl<'_>, types: &UnitTypeFacts) -> bool {
    let Some(members) = types.members_of(&decl.node.span) else { return false };
    let name = decl.name.as_str();
    let with = |suffix: &str| name.len() > suffix.len() && name.ends_with(suffix);
    if FORBIDDEN.iter().any(|s| with(s)) || (decl.node.kind == "enum_declaration" && (with("Flag") || with("Flags"))) {
        return true;
    }
    if decl.node.kind == "delegate_declaration" {
        return false;
    }
    DERIVED.iter().filter(|(suffix, _)| with(suffix)).any(|(_, base)| !members.ancestors.iter().any(|a| a.name == *base))
}
