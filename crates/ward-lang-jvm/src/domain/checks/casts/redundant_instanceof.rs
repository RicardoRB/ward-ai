//! `instanceof` tests of the type the value already has.
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

const TYPE_TYPE: &str = "typeType";

fn same_static_type(operand: &SyntaxNode, target: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let written = if target.kind == TYPE_TYPE {
        Some(target)
    } else {
        all_descendants(target)
            .into_iter()
            .find(|node| node.kind == TYPE_TYPE)
    };
    let declared = written.and_then(|node| types.type_of(&node.span));
    let actual = types.type_of(&operand.span);
    matches!((declared, actual), (Some(d), Some(a)) if !a.primitive && a.name == d.name && a.array_depth == d.array_depth)
}

/// Reports `x instanceof T` where the static type of `x` is already `T`.
pub fn redundant_instanceof() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|test| {
                let parts = &test.children;
                (1..parts.len().saturating_sub(1))
                    .find(|&i| text(&parts[i]) == "instanceof")
                    .is_some_and(|i| same_static_type(&parts[0], &parts[i + 1], types))
            })
            .map(|test| test.span)
            .collect()
    })
}

/// What `redundant-instanceof` reads.
#[must_use]
pub fn instanceof_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION, TYPE_TYPE], &[FactKind::Type])
}
