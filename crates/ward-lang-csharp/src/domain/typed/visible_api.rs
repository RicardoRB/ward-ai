//! The rules on what an assembly shows: a reference parameter on a method that callers outside
//! the assembly can reach (`reference-parameter-on-visible-method`) and a public type in an
//! executable project (`public-type-could-be-internal`). A method that has the name and parameter
//! count of an inherited one is left out: it carries out a signature someone else wrote.

use super::tree::type_declarations;
use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeKind, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("public-type-could-be-internal", (PUBLIC_KINDS, &[FactKind::Members, FactKind::Shape], public_in_executable)),
    ("reference-parameter-on-visible-method", (REFERENCE_KINDS, &[FactKind::Type, FactKind::Members], reference_parameter)),
];

pub(super) const REFERENCE_KINDS: &[&str] = &["class_declaration", "struct_declaration", "parameter"];
pub(super) const PUBLIC_KINDS: &[&str] = &["class_declaration", "struct_declaration", "union_declaration", "interface_declaration", "enum_declaration", "record_declaration", "delegate_declaration"];
/// The library classes that every type of a kind has above it.
const IMPLIED_BASES: [&str; 4] = ["System.Object", "System.ValueType", "System.Enum", "System.MulticastDelegate"];

pub(super) fn reference_parameter(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration") && d.externally_visible) {
        let Some(members) = types.members_of(&decl.node.span) else { continue };
        let methods = decl.members.iter().filter(|m| m.body.kind == "method_declaration" && !m.attributed && (m.mods.contains("public") || m.mods.contains("protected")) && !["override", "extern"].iter().any(|w| m.mods.contains(*w)));
        for method in methods.filter(|m| !name_text(child(m.body, "member_name").unwrap_or(m.body)).starts_with("Try")) {
            let Some(list) = child(method.body, "parameter_list") else { continue };
            let count = children(list, "parameter").count();
            let name = child(method.body, "member_name").map(name_text).unwrap_or_default();
            // A method that carries out an inherited signature cannot change how it takes its parameters.
            if members.inherited_methods.iter().any(|m| m.name == name && m.parameters.len() == count) {
                continue;
            }
            for parameter in children(list, "parameter").filter(|p| passed_by_reference(p) && types.type_of(&p.span).is_some()) {
                found.extend(child(parameter, "identifier").map(|id| id.span));
            }
        }
    }
    found
}

fn passed_by_reference(parameter: &SyntaxNode) -> bool {
    child(parameter, "parameter_modifier").is_some_and(|m| matches!(text(m).as_str(), "ref" | "out"))
}

pub(super) fn public_in_executable(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let executable = types.project().and_then(|p| p.output_type.as_deref()).is_some_and(|o| matches!(o.to_ascii_lowercase().as_str(), "exe" | "winexe"));
    if !executable {
        return Vec::new();
    }
    type_declarations(root)
        .into_iter()
        .filter(|d| d.externally_visible && d.mods.contains("public") && !d.members.iter().any(|m| m.attributed))
        .filter(|d| types.members_of(&d.node.span).is_some_and(|m| m.annotations.is_empty() && plain_bases(m)))
        .filter(|d| types.shape_of(&d.node.span).is_none_or(|s| s.kind != TypeKind::Annotation))
        .map(|d| d.name_span())
        .collect()
}

/// Whether the type has no library base class beyond the ones its kind implies: a framework base
/// class (a controller, a hub) is found by reflection and has to be public.
fn plain_bases(members: &ward_analysis_api::domain::types::TypeMembers) -> bool {
    members.ancestors.iter().zip(&members.ancestor_kinds).all(|(a, k)| *k != TypeKind::Class || IMPLIED_BASES.contains(&a.name.as_str()) || !a.name.starts_with("System.") && !a.name.starts_with("Microsoft."))
}
