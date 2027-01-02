//! The checks on what a name or path resolves to.
use super::super::factories::{message_only};
use crate::domain::fact_lints as facts;
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-cast-enum-constructor".to_owned(), message_only(facts::cast_enum_constructor)),
        ("rust-rest-pat-in-fully-bound-structs".to_owned(), message_only(facts::rest_pat_in_fully_bound_structs)),
        ("rust-rest-pattern-accessible-field".to_owned(), message_only(facts::rest_pattern_accessible_field)),
        ("rust-invalid-regex".to_owned(), message_only(facts::invalid_regex)),
        ("rust-serde-api-misuse".to_owned(), message_only(facts::serde_api_misuse)),
        ("rust-unused-async-trait-impl".to_owned(), message_only(facts::unused_async_trait_impl)),
    ]
}
