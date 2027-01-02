//! `equatable-and-equals-mismatch`: a struct that overrides `Equals(object)` without implementing
//! `IEquatable<Self>`, and a class or struct that implements `IEquatable<Self>` without overriding
//! `Equals(object)`. The base list must be fully known, or nothing is reported.

use super::tree::{TypeDecl, type_declarations};
use crate::domain::syntax::{child, children, name_text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeKind, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("equatable-and-equals-mismatch", (&["class_declaration", "struct_declaration"], &[FactKind::Shape, FactKind::Members], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration") && !d.mods.contains("static")) {
        let (Some(shape), Some(members)) = (types.shape_of(&decl.node.span), types.members_of(&decl.node.span)) else { continue };
        let Some(own) = members.methods.iter().find_map(|m| m.declaring_type.as_ref()) else { continue };
        let equatable = shape.supertypes.iter().any(|s| s.name == "System.IEquatable" && s.arguments.first().is_some_and(|a| a.name == own.name && a.array_depth == 0));
        let overrides = overrides_equals(decl);
        let is_struct = shape.kind == TypeKind::Struct;
        if (is_struct && overrides && !equatable) || (equatable && !overrides && !equals_inherited(members)) {
            found.push(name_span(decl));
        }
    }
    found
}

/// An `Equals(object)` that an ancestor other than `object` overrides counts as overridden here.
fn equals_inherited(members: &ward_analysis_api::domain::types::TypeMembers) -> bool {
    members.inherited_methods.iter().any(|m| m.name == "Equals" && m.is_override == Some(true) && m.parameters.len() == 1)
}

fn overrides_equals(decl: &TypeDecl<'_>) -> bool {
    decl.members.iter().any(|m| {
        m.body.kind == "method_declaration" && m.mods.contains("override") && child(m.body, "member_name").map(name_text).as_deref() == Some("Equals") && parameter_count(m.body) == 1
    })
}

fn parameter_count(method: &SyntaxNode) -> usize {
    child(method, "parameter_list").map_or(0, |list| children(list, "parameter").count())
}

fn name_span(decl: &TypeDecl<'_>) -> Span {
    child(decl.node, "identifier").map_or(decl.node.span, |name| name.span)
}
