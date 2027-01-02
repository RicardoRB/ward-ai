//! Type arguments written in record patterns.
use crate::domain::checks::node_readers::{has};
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_engine::domain::check::visits;

/// A record pattern that spells out the type arguments of its record.
pub fn record_pattern_type_arguments() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "pattern")
            .into_iter()
            .map(|v| v.node)
            .filter(|p| has(p, "'('"))
            .filter(|p| {
                kid(p, "typeType")
                    .is_some_and(|t| all_descendants(t).iter().any(|d| d.kind == "typeArguments"))
            })
            .map(|p| Hit::at(p.span))
            .collect()
    })
}
