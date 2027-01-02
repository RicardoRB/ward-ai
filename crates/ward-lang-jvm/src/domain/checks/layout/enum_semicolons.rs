//! The `;` of an enum with nothing after it.
use crate::domain::checks::node_readers::{has};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::visits;

/// The `;` that ends the constants of an enum that declares nothing after it.
pub fn enum_semicolon_only() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "enumBodyDeclarations")
            .into_iter()
            .filter(|v| v.node.children.iter().all(|c| c.kind == "';'"))
            .filter(|v| v.parent().is_some_and(|p| has(p, "enumConstants")))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
