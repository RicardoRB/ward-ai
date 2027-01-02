//! Unguarded fields of `@ThreadSafe` classes.
use crate::domain::checks::jnodes::{annotation_simple_name, annotation_texts, members_of};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::{text, visits};

/// A non-final, non-volatile field without `@GuardedBy` in a `@ThreadSafe` class.
pub fn thread_safe_fields() -> FindBoxed {
    const TYPES: [&str; 3] = ["classDeclaration", "enumDeclaration", "recordDeclaration"];
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| TYPES.contains(&k)) {
            let safe = visit.ancestors.last().is_some_and(|parent| {
                annotation_texts(parent)
                    .iter()
                    .any(|a| annotation_simple_name(a) == "ThreadSafe")
            });
            if !safe {
                continue;
            }
            hits.extend(
                members_of(visit.node)
                    .into_iter()
                    .filter(|m| m.node.kind == members::FIELD)
                    .filter(|m| {
                        let words: Vec<String> = m
                            .holder
                            .children
                            .iter()
                            .filter(|c| {
                                c.kind == "modifier" || c.kind == "classOrInterfaceModifier"
                            })
                            .map(text)
                            .collect();
                        !words.iter().any(|w| w == "final" || w == "volatile")
                            && !annotation_texts(m.holder)
                                .iter()
                                .any(|a| annotation_simple_name(a) == "GuardedBy")
                    })
                    .map(|m| Hit::at(m.holder.span)),
            );
        }
        hits
    })
}
