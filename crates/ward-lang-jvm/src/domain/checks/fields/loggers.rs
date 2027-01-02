//! Classes with more than one logger.
use crate::domain::checks::node_readers::{classes};
use crate::domain::checks::jnodes::{
    field_names, kid, members_of, simple_name,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::text;

/// A class that declares more than one logger.
pub fn more_than_one_logger() -> FindBoxed {
    Box::new(|root, _| {
        classes(root)
            .into_iter()
            .filter(|class| {
                members_of(class)
                    .into_iter()
                    .map(|m| m.node)
                    .filter(|n| n.kind == members::FIELD)
                    .filter(|field| {
                        let written = kid(field, "typeType").map(text).unwrap_or_default();
                        matches!(simple_name(&written), "Logger" | "Log")
                    })
                    .map(|field| field_names(field).len())
                    .sum::<usize>()
                    > 1
            })
            .map(|class| Hit::at(class.span))
            .collect()
    })
}
