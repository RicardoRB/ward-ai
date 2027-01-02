//! `non-serializable-field`: an instance field of a class or struct marked `Serializable` whose
//! type is a class or struct of the project (declared in this file or another) that is not
//! serializable, and that is not marked `NonSerialized`. The facts of the field's type say that it
//! provably is not: no `Serializable` mark on any part, and nothing it inherits from outside the
//! project. A framework type, a generic or array type, an interface and an abstract class are left
//! alone, and so is a declaring type with a base from outside the project, which may implement
//! `ISerializable` and write its own state.

use super::serialized::{declared_names, field_named, has_attribute};
use super::tree::type_declarations;
use crate::domain::syntax::child;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("non-serializable-field", (KINDS, &[FactKind::Members, FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["class_declaration", "struct_declaration", "type_"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration")) {
        let Some(members) = types.members_of(&decl.node.span) else { continue };
        let own_state = members.ancestors.iter().all(|a| a.name == "System.Object" || a.name == "System.ValueType" || !a.name.starts_with("System."));
        if !has_attribute(&members.annotations, "Serializable") || !own_state {
            continue;
        }
        for member in decl.members.iter().filter(|m| m.body.kind == "field_declaration") {
            let Some(written) = child(member.body, "type_") else { continue };
            let plain = types.type_of(&written.span).is_some_and(|t| t.array_depth == 0 && t.arguments.is_empty());
            let unserializable = plain && types.reach_of(&written.span).is_some_and(|reach| reach.not_serializable);
            let stored = |name: &String| field_named(&members.fields, name).is_some_and(|f| !f.is_static && !has_attribute(&f.annotations, "NonSerialized"));
            if unserializable && declared_names(member.body).iter().any(stored) {
                found.push(member.body.span);
            }
        }
    }
    found
}
