//! Lambda blocks that only return.
use crate::domain::checks::node_readers::{has};
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::visits;

const EXPRESSION: &str = "expression";

const STATEMENT: &str = "statement";

/// A lambda whose block body is a single `return` with a value.
pub fn block_lambda_return() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "lambdaBody")
            .into_iter()
            .map(|v| v.node)
            .filter(|body| {
                let Some(block) = kid(body, "block") else {
                    return false;
                };
                let statements = kids(block, "blockStatement");
                statements.len() == 1
                    && kid(statements[0], STATEMENT).is_some_and(|s| has(s, "'return'") && has(s, EXPRESSION))
            })
            .map(|body| Hit::at(body.span))
            .collect()
    })
}
