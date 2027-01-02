//! Hash collections with enum keys.
use crate::domain::checks::resolved_targets::is_enum;
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::text;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

const IDENTIFIER: &str = "identifier";

fn created_name(creator: &SyntaxNode) -> String {
    all_descendants(creator)
        .into_iter()
        .find(|node| node.kind == IDENTIFIER)
        .map(text)
        .unwrap_or_default()
}

/// What `use-enum-collections` reads.
#[must_use]
pub fn shapes_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION, "typeType"], &[FactKind::Shape])
}

/// Reports a `HashMap` or `HashSet` created with an enum key.
pub fn use_enum_collections() -> TypedFind {
    Box::new(|root, types| {
        all_descendants(root)
            .into_iter()
            .filter(|creator| {
                creator.kind == "creator"
                    && matches!(created_name(creator).as_str(), "HashMap" | "HashSet")
                    && all_descendants(creator)
                        .into_iter()
                        .find(|node| node.kind == "typeType")
                        .is_some_and(|key| is_enum(key, types))
            })
            .map(|creator| creator.span)
            .collect()
    })
}
