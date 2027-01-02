//! Calls on arrays that an array does not answer as the code expects.
use crate::domain::checks::finder_checks::{TypedFind, descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

const METHOD_CALL: &str = "methodCall";

const IDENTIFIER: &str = "identifier";

/// What `array-receiver-call` reads.
#[must_use]
pub fn array_receiver_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

/// Reports `array.method(...)` with `arguments` arguments.
pub fn array_receiver_call(method: String, arguments: usize) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|call| calls_on_array(call, &method, arguments, types))
            .map(|call| call.span)
            .collect()
    })
}

fn calls_on_array(
    call: &SyntaxNode,
    method: &str,
    arguments: usize,
    types: &UnitTypeFacts,
) -> bool {
    let (Some(first), Some(invoked)) = (
        call.children.first(),
        call.children.iter().find(|part| part.kind == METHOD_CALL),
    ) else {
        return false;
    };
    first.kind == EXPRESSION
        && invoked
            .children
            .iter()
            .any(|child| child.kind == IDENTIFIER && text(child) == method)
            && argument_count(invoked) == arguments
            && types
            .type_of(&first.span)
            .is_some_and(|ty| ty.array_depth > 0)
}

fn argument_count(invoked: &SyntaxNode) -> usize {
    descendants(invoked, "expressionList")
        .first()
        .map_or(0, |list| {
            list.children
                .iter()
                .filter(|c| c.kind == EXPRESSION)
                .count()
        })
}
