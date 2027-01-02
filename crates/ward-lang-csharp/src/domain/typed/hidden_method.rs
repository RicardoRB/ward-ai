//! `base-class-method-hidden`: a method of a class that has the name and parameter count of an
//! inherited method, takes `object` where the inherited one takes a more specific type, and is
//! otherwise the same. A call with the specific type on the derived class picks the derived
//! method. The inherited method must come from a base class, not an interface the class implements, and both signatures must be known.

use super::tree::type_declarations;
use crate::domain::syntax::{child, children, name_text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, TypeKind, TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("base-class-method-hidden", (&["class_declaration"], &[FactKind::Members], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| d.node.kind == "class_declaration") {
        let Some(members) = types.members_of(&decl.node.span) else { continue };
        let methods = decl.members.iter().filter(|m| m.body.kind == "method_declaration" && !m.attributed && !["override", "new", "static"].iter().any(|w| m.mods.contains(*w)));
        for method in methods {
            let (Some(name), Some(list)) = (child(method.body, "member_name"), child(method.body, "parameter_list")) else { continue };
            let names: Vec<String> = children(list, "parameter").map(name_text).collect();
            let own = members.methods.iter().find(|m| m.name == name_text(name) && m.parameter_names == names);
            let from_base_class = |base: &CallTarget| {
                let owner = base.declaring_type.as_ref().map(|t| t.name.as_str());
                base.declaring_type_parameters.is_empty() && members.ancestors.iter().zip(&members.ancestor_kinds).any(|(a, k)| *k == TypeKind::Class && Some(a.name.as_str()) == owner)
            };
            if own.is_some_and(|own| members.inherited_methods.iter().any(|base| from_base_class(base) && hides(own, base))) {
                found.push(name.span);
            }
        }
    }
    found
}

fn is_object(ty: &TypeRef) -> bool {
    ty.name == "System.Object" && ty.array_depth == 0
}

/// Whether `own` differs from `base` only where it takes `object` for a more specific type.
fn hides(own: &CallTarget, base: &CallTarget) -> bool {
    let same_shape = own.name == base.name
        && own.parameters.len() == base.parameters.len()
        && !base.is_static
        && own.parameter_modifiers == base.parameter_modifiers
        && own.type_parameters.is_empty()
        && base.type_parameters.is_empty()
        && !own.parameters.is_empty();
    same_shape && own.parameters != base.parameters && own.parameters.iter().zip(&base.parameters).all(|(o, b)| o == b || (is_object(o) && !is_object(b)))
}
