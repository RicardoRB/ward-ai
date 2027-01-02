//! Checks of `equals(Object)` methods: a cast of the argument without a class test, and an
//! `instanceof` of a class that is neither a supertype nor a subtype.
use crate::domain::checks::jnodes::{methods_of, name, parameter_types};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeMembers, TypeShape, UnitTypeFacts};
use ward_analysis_api::domain::types::TypeKind;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

/// The finder of the `unchecked-equals-cast` check.
pub fn unchecked_equals_cast() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|kind| kind == "classDeclaration")
            .iter()
            .flat_map(|class| methods_of(class.node))
            .filter(|method| name(method) == "equals" && parameter_types(method) == ["Object"])
            .filter_map(unguarded_cast)
            .map(|cast| Hit::at(cast.span))
            .collect()
    })
}

fn unguarded_cast(method: &SyntaxNode) -> Option<&SyntaxNode> {
    let nodes = all_descendants(method);
    let parameter = text(nodes.iter().find(|n| n.kind == "variableDeclaratorId")?);
    let cast = nodes.iter().find(|n| casts_parameter(n, &parameter))?;
    let guarded = nodes
        .iter()
        .any(|n| guards(n, &parameter) && n.span.start_offset() < cast.span.start_offset());
    (!guarded).then_some(*cast)
}

fn casts_parameter(node: &SyntaxNode, parameter: &str) -> bool {
    let [_, ty, _, operand] = node.children.as_slice() else {
        return false;
    };
    node.kind == "expression"
        && ty.kind == "typeType"
        && text(ty) != "Object"
        && text(operand) == parameter
}

fn guards(node: &SyntaxNode, parameter: &str) -> bool {
    if node.kind == "expression" && node.children.get(1).is_some_and(|c| c.kind == "'instanceof'") {
        return text(&node.children[0]) == parameter;
    }
    node.kind == "methodCall"
        && node
            .children
            .iter()
            .any(|part| part.kind == "identifier" && text(part) == "getClass")
}

/// What `incompatible-equals-operand` reads.
#[must_use]
pub fn incompatible_need() -> FactNeed {
    FactNeed::of(
        &["classDeclaration", "expression", "typeType"],
        &[FactKind::Type, FactKind::Shape, FactKind::Members],
    )
}

/// An `instanceof` test inside `equals` of a class unrelated to the class itself.
pub fn incompatible_equals_operand() -> TypedFind {
    Box::new(|root, types| {
        let mut found = Vec::new();
        for class in visits(root, &|kind| kind == "classDeclaration") {
            let (Some(own), Some(members)) = (
                types.type_of(&class.node.span),
                types.members_of(&class.node.span),
            ) else {
                continue;
            };
            let equals = methods_of(class.node).into_iter().filter(|m| name(m) == "equals" && parameter_types(m).len() == 1);
            for method in equals {
                found.extend(
                    all_descendants(method)
                        .into_iter()
                        .filter(|test| tests_unrelated(test, &own.name, members, types))
                        .map(|test| test.span),
                );
            }
        }
        found
    })
}

fn tests_unrelated(test: &SyntaxNode, own: &str, members: &TypeMembers, types: &UnitTypeFacts) -> bool {
    let [_, instance_of, tested] = test.children.as_slice() else {
        return false;
    };
    test.kind == "expression"
        && instance_of.kind == "'instanceof'"
        && tested.kind == "typeType"
        && unrelated(tested, own, members, types)
}

fn unrelated(tested: &SyntaxNode, own: &str, members: &TypeMembers, types: &UnitTypeFacts) -> bool {
    let plain_class = types
        .shape_of(&tested.span)
        .is_some_and(|shape: &TypeShape| shape.kind == TypeKind::Class);
    let (Some(name), Some(theirs)) = (types.type_of(&tested.span), types.members_of(&tested.span))
    else {
        return false;
    };
    plain_class
        && name.name != own
        && members.ancestors.iter().all(|a| a.name != name.name)
        && theirs.ancestors.iter().all(|a| a.name != own)
}
