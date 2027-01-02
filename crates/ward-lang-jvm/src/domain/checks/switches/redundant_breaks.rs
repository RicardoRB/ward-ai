//! `break` that an arrow rule does not need.
use crate::domain::checks::node_readers::has;
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::visits;

const STATEMENT: &str = "statement";

const BLOCK_STATEMENT: &str = "blockStatement";

/// A `break` that ends the block of an arrow rule of a switch.
pub fn unnecessary_break_in_switch() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "switchLabeledRule")
            .into_iter()
            .filter_map(|v| {
                let block = kid(kid(v.node, "switchRuleOutcome")?, "block")?;
                let last = kids(block, BLOCK_STATEMENT).last().copied()?;
                let statement = kid(last, STATEMENT)?;
                (statement.children.len() == 2 && has(statement, "'break'")).then(|| Hit::at(statement.span))
            })
            .collect()
    })
}
