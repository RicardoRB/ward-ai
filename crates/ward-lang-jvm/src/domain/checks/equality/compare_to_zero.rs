//! Results of `compareTo` compared with something else than zero.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

const COMPARISON_OPERATORS: [&str; 6] = ["==", "!=", "<", ">", "<=", ">="];

const COMPARE_NAMES: [&str; 2] = ["compareTo", "compare"];

const MIN_OPERANDS: usize = 3;

fn is_compare_call(operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&operand.span).is_some_and(|call| {
        COMPARE_NAMES.contains(&call.name.as_str())
            && call.return_type.as_ref().is_some_and(|ty| ty.name == "int")
    })
}

fn is_nonzero_literal(operand: &SyntaxNode, literal: &Builtin) -> bool {
    literal.is_whole_match(&text(operand))
}

/// Reports a comparison of a `compareTo` or `compare` result with an integer other than zero.
pub fn compare_to_zero() -> TypedFind {
    let literal = pattern("-?(?!0+L?$)\\d+L?");
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|node| node.children.len() >= MIN_OPERANDS)
            .filter(|node| {
                let parts = &node.children;
                let (left, right) = (&parts[0], &parts[parts.len() - 1]);
                let operator: String = parts[1..parts.len() - 1].iter().map(text).collect();
                COMPARISON_OPERATORS.contains(&operator.as_str())
                    && (is_compare_call(left, types) && is_nonzero_literal(right, &literal)
                        || is_compare_call(right, types) && is_nonzero_literal(left, &literal))
            })
            .map(|node| node.span)
            .collect()
    })
}

/// What `compare-to-zero` reads.
#[must_use]
pub fn compare_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}
