//! The checks on blocks and numbers.
use super::super::factories::{message_only};
use crate::domain::fact_lints as facts;
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-multiple-unsafe-ops-per-block".to_owned(), message_only(facts::multiple_unsafe_ops_per_block)),
        ("rust-non-zero-suggestions".to_owned(), message_only(facts::non_zero_suggestions)),
        ("rust-index-refutable-slice".to_owned(), message_only(facts::index_refutable_slice)),
        ("rust-pointers-in-nomem-asm-block".to_owned(), message_only(facts::pointers_in_nomem_asm_block)),
    ]
}
