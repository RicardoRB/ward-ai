//! Fields both `static` and `transient`.
use crate::domain::checks::jnodes::modifiers;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_engine::domain::check::{text, visits};

// ---- modifiers and annotations that do not fit ----

/// A field that is both `static` and `transient`: serialization never reads a static field.
pub fn transient_misuse() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == members::FIELD)
            .into_iter()
            .filter(|v| {
                let written = modifiers(v);
                written.iter().any(|m| m == "static") && written.iter().any(|m| m == "transient")
            })
            .flat_map(|v| {
                all_descendants(v.node)
                    .into_iter()
                    .filter(|n| n.kind == "variableDeclaratorId")
                    .map(|n| Hit::with(n.span, text(n)))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}
