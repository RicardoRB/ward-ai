//! `concrete-type-preferred`: a local variable declared with an interface type that starts as a new
//! object of one class and is never assigned again, so its declared type could be the class
//! itself. The variable must not be passed by `ref`, `out` or `in`, and the class must be a known
//! class (not a struct) that lists the interface, with the same type arguments, among its
//! ancestors (the table of ancestors keeps no type arguments, so the names are compared).

use super::body_locals::{Owner, methods, scopes_of, variables};
use crate::domain::syntax::child;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeKind, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("concrete-type-preferred", (KINDS, &[FactKind::Type, FactKind::Shape, FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["type_", "local_variable_declarator", "object_creation_expression", "primary_expression"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let scopes = scopes_of(root);
    let mut found = Vec::new();
    for method in methods(root) {
        for variable in variables(method, &scopes).iter().filter(|v| v.owner == Owner::Local && !v.writes()) {
            let (Some(written), Some(init)) = (variable.written, variable.init) else { continue };
            if interface_of_class(written, init, types) {
                found.push(written.span);
            }
        }
    }
    found
}

/// Whether `written` names an interface that the class `init` creates implements.
fn interface_of_class(written: &SyntaxNode, init: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (Some(declared), Some(class_node)) = (types.type_of(&written.span).filter(|t| t.array_depth == 0), (init.kind == "object_creation_expression").then(|| child(init, "type_")).flatten()) else { return false };
    let is_interface = types.shape_of(&written.span).is_some_and(|s| s.kind == TypeKind::Interface);
    let class = types.shape_of(&class_node.span).filter(|s| s.kind == TypeKind::Class && !s.is_abstract);
    is_interface && class.is_some() && types.members_of(&class_node.span).is_some_and(|m| m.ancestors.iter().any(|a| a.name == declared.name))
}
