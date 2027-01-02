//! The checks on parameters taken by more than needed, and transmutes (#1281).
use super::super::factories::{message_only};
use crate::domain::fact_lints as facts;
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-needless-pass-by-ref-mut".to_owned(), message_only(facts::needless_pass_by_ref_mut)),
        ("rust-needless-pass-by-value".to_owned(), message_only(facts::needless_pass_by_value)),
        ("rust-transmute-undefined-repr".to_owned(), message_only(facts::transmute_undefined_repr)),
    ]
}
