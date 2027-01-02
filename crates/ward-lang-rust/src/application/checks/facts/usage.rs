//! The checks on how a value is used.
use super::super::factories::{message_only};
use crate::domain::fact_lints as facts;
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-redundant-clone".to_owned(), message_only(facts::redundant_clone)),
        ("rust-collection-is-never-read".to_owned(), message_only(facts::collection_is_never_read)),
        ("rust-needless-type-cast".to_owned(), message_only(facts::needless_type_cast)),
        ("rust-readonly-write-lock".to_owned(), message_only(facts::readonly_write_lock)),
        ("rust-redundant-iter-cloned".to_owned(), message_only(facts::redundant_iter_cloned)),
        ("rust-unused-trait-names".to_owned(), message_only(facts::unused_trait_names)),
    ]
}
