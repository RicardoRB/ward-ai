//! Enums compared with `equals`.
use crate::domain::checks::resolved_targets::{is_enum, called_name};
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

/// What `enum-comparison` reads.
#[must_use]
pub fn calls_and_shapes_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Shape])
}

/// Reports `equals` calls whose receiver or argument is an enum.
pub fn enum_comparison() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|call| called_name(call, types) == Some("equals") && compares_enum(call, types))
            .map(|call| call.span)
            .collect()
    })
}

fn compares_enum(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    call.children
        .iter()
        .find(|child| child.kind == EXPRESSION)
        .is_some_and(|receiver| is_enum(receiver, types))
        || crate::domain::checks::call_readers::call_arguments(call)
        .iter()
        .any(|node| is_enum(node, types))
}
