//! The check of how many logical operators one expression chains.
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::RuleMatch;

use super::with_value;

/// The most `&&` and `||` operators one expression may hold.
const MAX_OPERATORS: usize = 3;
/// What an expression holds that is an expression of its own: its operators are counted there.
const SEPARATE: [&str; 9] = [
    "functionLiteral",
    "objectLiteral",
    "valueArguments",
    "annotatedLambda",
    "indexingSuffix",
    "lineStringLiteral",
    "ifExpression",
    "whenExpression",
    "tryExpression",
];

fn operators(node: &SyntaxNode) -> usize {
    if SEPARATE.contains(&node.kind.as_str()) {
        return 0;
    }
    let own = usize::from(node.kind == "'&&'" || node.kind == "'||'");
    own + node.children.iter().map(operators).sum::<usize>()
}

/// Each expression that chains more than three `&&` and `||` operators; an expression in
/// parentheses counts with the expression around it.
#[must_use]
pub fn boolean_complexity(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    visits(root, &|k| k == "expression")
        .into_iter()
        .filter(|visit| {
            !visit
                .parent()
                .is_some_and(|parent| parent.kind == "parenthesizedExpression")
        })
        .filter_map(|visit| {
            let count = operators(visit.node);
            (count > MAX_OPERATORS).then(|| {
                RuleMatch::at(visit.node.span, with_value(message, &count.to_string()))
            })
        })
        .collect()
}
