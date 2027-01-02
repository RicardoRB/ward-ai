//! The checks on shape rules whose advice needs a Rust version.
use crate::domain::lints;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody, forbidden_node};

/// A `forbidden-node` shape whose matches each say which Rust their advice needs.
fn versioned(need: lints::Need) -> CheckFactory {
    CheckFactory::with_modifiers(move |body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(lints::needing(Box::new(inner), need)))
    })
}

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-approx-constant".to_owned(), versioned(lints::tau_constant)),
        ("rust-question-mark".to_owned(), versioned(lints::question_mark_of_option)),
        ("rust-unnecessary-lazy-evaluations".to_owned(), versioned(lints::then_some)),
        ("rust-unnecessary-map-or".to_owned(), versioned(lints::map_or_predicate)),
        ("rust-duration-suboptimal-units".to_owned(), versioned(lints::duration_unit)),
        ("rust-option-as-ref-deref".to_owned(), versioned(lints::as_deref_of_result)),
        ("rust-manual-rem-euclid".to_owned(), versioned(lints::rem_euclid_in_constant)),
        ("rust-from-over-into".to_owned(), versioned(lints::from_of_foreign_type)),
    ]
}
