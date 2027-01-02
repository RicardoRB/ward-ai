//! Varargs calls whose last argument is a conditional of an array and a non-array.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::calls::call_match::need;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

const CONDITION_MARK: &str = "'?'";

const CONDITIONAL_PARTS: usize = 5;

const THEN: usize = 2;

const ELSE: usize = 4;

fn expressions(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|kind| kind == EXPRESSION)
        .iter()
        .map(|visit| visit.node)
        .collect()
}

/// What `varargs-conditional` reads.
#[must_use]
pub fn conditional_need() -> FactNeed {
    need()
}

/// A varargs call whose last argument is a conditional of an array and a non-array.
pub fn varargs_conditional() -> crate::domain::checks::finder_checks::TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter_map(|call| mixed_conditional(call, types))
            .collect()
    })
}

fn mixed_conditional(call: &SyntaxNode, types: &UnitTypeFacts) -> Option<ward_analysis_api::domain::ir::Span> {
    let target = types.call_target(&call.span).filter(|t| t.is_varargs)?;
    let arguments = call_arguments(call);
    if arguments.len() != target.parameters.len() {
        return None;
    }
    let last = arguments.last()?;
    let parts = &last.children;
    let ternary = parts.len() == CONDITIONAL_PARTS && parts[1].kind == CONDITION_MARK;
    let arrays = |part: &SyntaxNode| types.type_of(&part.span).map(|ty| ty.array_depth > 0);
    (ternary
        && matches!(
            (arrays(&parts[THEN]), arrays(&parts[ELSE])),
            (Some(a), Some(b)) if a != b
        ))
    .then_some(last.span)
}
