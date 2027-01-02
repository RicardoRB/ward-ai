//! Classes that extend an `@AutoValue` class.
use crate::domain::checks::jnodes::name;
use crate::domain::checks::finder_checks::{Hit, TypedHitFind};
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

/// What `extends-auto-value` reads.
#[must_use]
pub fn auto_value_need() -> FactNeed {
    FactNeed::of(&["classDeclaration"], &[FactKind::Members])
}

/// A class that extends a class annotated `@AutoValue`.
pub fn extends_auto_value() -> TypedHitFind {
    Box::new(|root, types| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classDeclaration") {
            let class = visit.node;
            if name(class).starts_with("AutoValue_") {
                continue;
            }
            let parts = &class.children;
            let found = parts
                .windows(2)
                .find(|pair| pair[0].kind == "'extends'")
                .map(|pair| &pair[1]);
            let Some(superclass) = found else { continue };
            let annotated = types.members_of(&superclass.span).is_some_and(|known| {
                known
                    .annotations
                    .iter()
                    .any(|a| a == "com.google.auto.value.AutoValue")
            });
            if annotated {
                hits.push(Hit::with(class.span, text(superclass)));
            }
        }
        hits
    })
}
