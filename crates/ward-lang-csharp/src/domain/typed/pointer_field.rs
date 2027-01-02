//! `serialized-type-with-pointer-field`: a class or struct marked `[Serializable]` that declares an
//! instance field or property of a pointer type, which the serializer writes and reads as an
//! address. A static member and a field marked `[NonSerialized]` are not serialized. The marker is
//! read from the type facts, so the parts of a partial type count together.

use super::serialized::{declared_names, field_named, has_attribute};
use super::tree::class_and_struct_declarations;
use crate::domain::syntax::child;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FieldRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("serialized-type-with-pointer-field", (super::serialized::KINDS, &[FactKind::Members], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in class_and_struct_declarations(root).iter() {
        let Some(members) = types.members_of(&decl.node.span).filter(|m| has_attribute(&m.annotations, "Serializable")) else { continue };
        let pointers = decl.members.iter().filter(|m| m.body.kind == "field_declaration" || m.body.kind == "property_declaration").filter(|m| is_pointer(m.body));
        for member in pointers {
            let serialized = |name: &String| field_named(&members.fields, name).is_some_and(is_serialized);
            if declared_names(member.body).iter().any(serialized) {
                found.push(member.body.span);
            }
        }
    }
    found
}

fn is_pointer(body: &SyntaxNode) -> bool {
    child(body, "type_").is_some_and(|ty| ty.children.first().is_some_and(|c| c.kind == "pointer_type"))
}

fn is_serialized(field: &FieldRef) -> bool {
    !field.is_static && !has_attribute(&field.annotations, "NonSerialized")
}
