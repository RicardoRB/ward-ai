//! Assignments to the variable of a `catch` clause.
use crate::domain::checks::node_readers::only;
use crate::domain::checks::jsyntax::{
    assignment_target, assignments, name_of,
};
use crate::domain::checks::finder_checks::{Find, Hit};

/// An assignment to the variable of a `catch` clause.
pub const AVOID_REASSIGNING_CATCH_VARIABLES: Find = |root, _| {
    let mut hits = Vec::new();
    for clause in only("catchClause", root) {
        let name = name_of(clause);
        hits.extend(
            assignments(clause)
                .into_iter()
                .filter(|assignment| assignment_target(assignment) == name)
                .map(|assignment| Hit::with(assignment.span, name.clone())),
        );
    }
    hits
};
