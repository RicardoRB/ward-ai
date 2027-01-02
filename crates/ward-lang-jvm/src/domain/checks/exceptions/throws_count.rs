//! How many exceptions a `throws` clause lists.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::jsyntax::type_modifiers;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::visits;

/// A method that lists more than `max` exceptions in its `throws` clause.
pub fn throws_count(max: usize, ignore_private: bool) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| {
            k == members::METHOD || k == "interfaceMethodDeclaration"
        })
        .into_iter()
        .filter_map(|visit| {
            let count: usize = kids(visit.node, "qualifiedNameList")
                .into_iter()
                .map(|list| kids(list, "qualifiedName").len())
                .sum();
            let private = ignore_private && type_modifiers(&visit).iter().any(|m| m == "private");
            (count > max && !private).then(|| Hit::with(visit.node.span, count.to_string()))
        })
        .collect()
    })
}
