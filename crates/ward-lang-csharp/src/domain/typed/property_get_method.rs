//! `property-name-matches-get-method`: an externally visible class or struct has a visible
//! property `Name` and a visible method `GetName`, declared in the type or inherited. The report
//! is on the property. `GetType` is left out, as every type has it.

use super::tree::{Member, TypeDecl, class_and_struct_declarations};
use crate::domain::syntax::{attribute_names, child, name_text};
use super::serialized::has_attribute;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{Accessibility, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("property-name-matches-get-method", (&["class_declaration", "struct_declaration"], &[FactKind::Members], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in class_and_struct_declarations(root).iter().filter(|d| d.externally_visible) {
        let Some(members) = types.members_of(&decl.node.span) else { continue };
        let inherited: Vec<&str> = members
            .inherited_methods
            .iter()
            .filter(|m| matches!(m.accessibility, Some(Accessibility::Public | Accessibility::Protected | Accessibility::ProtectedInternal)))
            .map(|m| m.name.as_str())
            .collect();
        found.extend(properties(decl).filter(|(name, _)| has_getter_method(decl, &inherited, name)).map(|(_, span)| span));
    }
    found
}

fn visible(member: &Member<'_>) -> bool {
    member.mods.contains("public") || member.mods.contains("protected")
}

/// The name and the span of each visible property written with a plain name.
fn properties<'a>(decl: &'a TypeDecl<'_>) -> impl Iterator<Item = (String, Span)> + 'a {
    decl.members.iter().filter(|m| m.body.kind == "property_declaration" && visible(m)).filter_map(|m| {
        let name = name_text(child(m.body, "member_name")?);
        (!name.is_empty() && name != "Type").then_some((name, child(m.body, "member_name")?.span))
    })
}

fn has_getter_method(decl: &TypeDecl<'_>, inherited: &[&str], property: &str) -> bool {
    let wanted = format!("Get{property}");
    inherited.contains(&wanted.as_str()) || decl.members.iter().any(|m| m.body.kind == "method_declaration" && visible(m) && !has_attribute(&attribute_names(m.declaration), "Obsolete") && child(m.body, "member_name").map(name_text).as_deref() == Some(wanted.as_str()))
}
