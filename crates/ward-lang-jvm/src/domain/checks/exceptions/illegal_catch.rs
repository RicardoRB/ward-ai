//! Catches of exception classes a rule forbids.
use crate::domain::checks::node_readers::{only};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_engine::domain::check::text;

/// A `catch` of one of `illegal` exception classes.
pub fn illegal_catch(illegal: BTreeSet<String>) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for clause in only("catchClause", root) {
            for catch_type in clause.children.iter().filter(|c| c.kind == "catchType") {
                for name in catch_type
                    .children
                    .iter()
                    .filter(|c| c.kind == "qualifiedName")
                {
                    let written = text(name);
                    if illegal.contains(&written) {
                        hits.push(Hit::with(clause.span, written));
                    }
                }
            }
        }
        hits
    })
}
