//! Assignments inside a larger expression.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::visits;

const EXPRESSION: &str = "expression";

const STATEMENT: &str = "statement";

const ASSIGNMENTS: [&str; 12] = [
    "'='", "'+='", "'-='", "'*='", "'/='", "'%='", "'&='", "'|='", "'^='", "'<<='", "'>>='",
    "'>>>='",
];

/// An assignment that is part of a larger expression, except in the condition of a `while` or `do`.
pub fn inner_assignment() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .filter(|v| v.node.children.iter().any(|c| ASSIGNMENTS.contains(&c.kind.as_str())))
            .filter(|v| {
                v.parent()
                    .is_some_and(|p| matches!(p.kind.as_str(), "expression" | "primary" | "variableInitializer"))
            })
            .filter(|v| {
                let nearest = v.ancestors.iter().rev().find(|a| a.kind == STATEMENT);
                !nearest.is_some_and(|s| {
                    s.children
                        .first()
                        .is_some_and(|c| c.kind == "'while'" || c.kind == "'do'")
                })
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
