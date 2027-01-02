//! `unsafe-dataset-in-serializable-type`: a class or struct that is serialized and has a member of
//! the type `DataSet` or `DataTable`. A type is serialized by `[Serializable]` (every instance field
//! and automatic property, except one marked `[NonSerialized]`), by `[DataContract]` (the members
//! marked `[DataMember]`) or by `[XmlRoot]`, `[XmlType]` or `[XmlInclude]` (the public instance
//! members not marked `[XmlIgnore]`). The member type must resolve to the library type itself.

use super::serialized::{declared_names, field_named, has_attribute, stores_value};
use super::tree::{Member, type_declarations};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{Accessibility, FieldRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("unsafe-dataset-in-serializable-type", (super::serialized::KINDS, &[FactKind::Members], find)),
];

const DATA_TYPES: [&str; 2] = ["System.Data.DataSet", "System.Data.DataTable"];

/// How the type of a declaration is serialized.
struct Modes {
    binary: bool,
    contract: bool,
    xml: bool,
}

impl Modes {
    fn of(attributes: &[String]) -> Self {
        Self {
            binary: has_attribute(attributes, "Serializable"),
            contract: has_attribute(attributes, "DataContract"),
            xml: ["XmlRoot", "XmlType", "XmlInclude"].iter().any(|name| has_attribute(attributes, name)),
        }
    }

    fn serializes(&self, field: &FieldRef, member: &Member<'_>) -> bool {
        if field.is_static {
            return false;
        }
        let note = &field.annotations;
        (self.binary && stores_value(member.body) && !has_attribute(note, "NonSerialized"))
            || (self.contract && has_attribute(note, "DataMember"))
            || (self.xml && field.accessibility == Some(Accessibility::Public) && !has_attribute(note, "XmlIgnore"))
    }
}

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration")) {
        let Some(members) = types.members_of(&decl.node.span) else { continue };
        let modes = Modes::of(&members.annotations);
        for member in decl.members.iter().filter(|m| matches!(m.body.kind.as_str(), "field_declaration" | "property_declaration")) {
            let unsafe_member = |name: &String| field_named(&members.fields, name).is_some_and(|f| holds_data_set(f) && modes.serializes(f, member));
            if declared_names(member.body).iter().any(unsafe_member) {
                found.push(member.body.span);
            }
        }
    }
    found
}

fn holds_data_set(field: &FieldRef) -> bool {
    field.ty.as_ref().is_some_and(|ty| ty.array_depth == 0 && DATA_TYPES.contains(&ty.name.as_str()))
}
