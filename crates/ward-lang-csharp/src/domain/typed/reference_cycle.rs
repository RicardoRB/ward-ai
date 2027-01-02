//! `reference-cycle-in-deserialized-graph`: a class or struct marked `[Serializable]` with an
//! instance field or automatic property that holds the type itself, as the plain type, an array of
//! it or a type argument (`List<Node>`). The serializer rebuilds the cycle, and code that walks the
//! rebuilt graph can loop for ever. A static member and a `[NonSerialized]` field are not
//! serialized. A type that writes its own state through `ISerializable` is left out, and the field
//! type must be known.

use super::serialized::{declared_names, field_named, has_attribute, stores_value};
use super::tree::{class_and_struct_declarations, has_ancestor};
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("reference-cycle-in-deserialized-graph", (super::serialized::KINDS, &[FactKind::Members], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in class_and_struct_declarations(root).iter() {
        let Some(members) = types.members_of(&decl.node.span).filter(|m| has_attribute(&m.annotations, "Serializable")).filter(|m| !has_ancestor(m, "System.Runtime.Serialization.ISerializable")) else { continue };
        for member in decl.members.iter().filter(|m| matches!(m.body.kind.as_str(), "field_declaration" | "property_declaration") && stores_value(m.body)) {
            let cyclic = |name: &String| field_named(&members.fields, name).is_some_and(|f| !f.is_static && !has_attribute(&f.annotations, "NonSerialized") && f.ty.as_ref().is_some_and(|t| mentions(t, &decl.name)));
            if declared_names(member.body).iter().any(cyclic) {
                found.push(member.body.span);
            }
        }
    }
    found
}

/// Whether the type is the type called `name`, or has it as a type argument.
fn mentions(ty: &TypeRef, name: &str) -> bool {
    let own = ty.name.rsplit(['.', '+']).next() == Some(name);
    own || ty.arguments.iter().any(|a| mentions(a, name))
}
