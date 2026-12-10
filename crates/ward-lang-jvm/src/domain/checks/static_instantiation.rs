//! `new T(...)` where `T` is a plain class with only static methods and fields, so that the
//! instance carries nothing. Nothing is reported when the members or the shape are unknown, when
//! the creation has a class body, or when a supertype adds an instance member.
use super::support::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeKind, TypeMembers, UnitTypeFacts};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const OBJECT: &str = "java.lang.Object";

/// What the check reads: expressions with the members and shape of the created type.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Members, FactKind::Shape])
}

/// The finder of the static-class-instantiation check.
pub fn static_class_instantiation() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .iter()
            .map(|visit| visit.node)
            .filter(|node| node.children.iter().any(plain_creator) && static_only(node, types))
            .map(|node| node.span)
            .collect()
    })
}

fn plain_creator(node: &SyntaxNode) -> bool {
    node.kind == "creator"
        && !node.children.iter().any(|rest| {
            rest.kind == "classCreatorRest" && rest.children.iter().any(|p| p.kind == "classBody")
        })
}

fn static_only(creation: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let plain = types
        .shape_of(&creation.span)
        .is_some_and(|shape| shape.kind == TypeKind::Class && !shape.is_abstract);
    plain && types.members_of(&creation.span).is_some_and(only_static)
}

fn only_static(members: &TypeMembers) -> bool {
    let methods: Vec<_> = members
        .methods
        .iter()
        .filter(|method| !method.name.starts_with('<'))
        .collect();
    members.unresolved_methods == 0
        && !methods.is_empty()
        && methods.iter().all(|method| method.is_static)
        && members.fields.iter().all(|field| field.is_static)
        && members.inherited_fields.iter().all(|field| field.is_static)
        && members.inherited_methods.iter().all(|method| {
            method.is_static
                || method
                    .declaring_type
                    .as_ref()
                    .is_some_and(|ty| ty.name == OBJECT)
        })
        && members
            .ancestors
            .iter()
            .all(|ancestor| ancestor.name == OBJECT)
}
