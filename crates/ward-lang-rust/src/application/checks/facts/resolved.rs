//! The checks on the compiler's name resolution.
use super::super::factories::{message_only};
use crate::domain::fact_lints as facts;
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-dead-code".to_owned(), message_only(facts::dead_code)),
        ("rust-clone-on-copy".to_owned(), message_only(facts::clone_on_copy)),
        ("rust-unused-imports".to_owned(), message_only(facts::unused_imports)),
    ]
}
