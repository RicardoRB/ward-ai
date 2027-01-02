//! Dropped results of `ResultSet.next()`.
use crate::domain::checks::resolved_targets::{declaring_type, called_name};
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

const STATEMENT: &str = "statement";

const SEMICOLON: &str = "';'";

/// What `check-result-set` reads.
#[must_use]
pub fn calls_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call])
}

/// Reports a statement that drops the result of `ResultSet.next()`.
pub fn check_result_set() -> TypedFind {
    Box::new(|root, types| {
        let mut spans = Vec::new();
        for visit in visits(root, &|kind| kind == STATEMENT) {
            let expression = visit.node.children.first().filter(|c| c.kind == EXPRESSION);
            let ends = visit.node.children.iter().any(|c| c.kind == SEMICOLON);
            spans.extend(
                expression
                    .filter(|call| ends && ignores_next(call, types))
                    .map(|call| call.span),
            );
        }
        spans
    })
}

fn ignores_next(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    called_name(call, types) == Some("next")
        && declaring_type(call, types) == Some("java.sql.ResultSet")
}
