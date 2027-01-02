//! The checks on borrows and conversions.
use super::super::factories::{message_only};
use crate::domain::fact_lints as facts;
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-chunks-exact-to-as-chunks".to_owned(), message_only(facts::chunks_exact_to_as_chunks)),
        ("rust-inherent-to-string-shadow-display".to_owned(), message_only(facts::inherent_to_string_shadow_display)),
        ("rust-iter-with-drain".to_owned(), message_only(facts::iter_with_drain)),
        ("rust-boxed-local".to_owned(), message_only(facts::boxed_local)),
        ("rust-needless-borrows-for-generic-args".to_owned(), message_only(facts::needless_borrows_for_generic_args)),
    ]
}
