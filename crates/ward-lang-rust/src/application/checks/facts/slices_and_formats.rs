//! The checks on slices, indexes and format strings.
use super::super::factories::{message_only};
use crate::domain::fact_lints as facts;
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-uninhabited-references".to_owned(), message_only(facts::uninhabited_references)),
        ("rust-redundant-slicing".to_owned(), message_only(facts::redundant_slicing)),
        ("rust-missing-asserts-for-indexing".to_owned(), message_only(facts::missing_asserts_for_indexing)),
        ("rust-uninlined-format-args".to_owned(), message_only(facts::uninlined_format_args)),
    ]
}
