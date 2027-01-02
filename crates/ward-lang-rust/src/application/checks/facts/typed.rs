//! The checks on calls and values of a known type.
use super::super::factories::{message_only};
use crate::domain::fact_lints as facts;
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-iter-out-of-bounds".to_owned(), message_only(facts::iter_out_of_bounds)),
        ("rust-by-ref-peekable-peek".to_owned(), message_only(facts::by_ref_peekable_peek)),
        ("rust-unnecessary-mut-passed".to_owned(), message_only(facts::unnecessary_mut_passed)),
        ("rust-let-underscore-future".to_owned(), message_only(facts::let_underscore_future)),
        ("rust-let-underscore-must-use".to_owned(), message_only(facts::let_underscore_must_use)),
        ("rust-mismatched-bit-width-type".to_owned(), message_only(facts::mismatched_bit_width_type)),
        ("rust-invalid-upcast-comparisons".to_owned(), message_only(facts::invalid_upcast_comparisons)),
        ("rust-volatile-composites".to_owned(), message_only(facts::volatile_composites)),
        ("rust-coerce-container-to-any".to_owned(), message_only(facts::coerce_container_to_any)),
        ("rust-unit-arg".to_owned(), message_only(facts::unit_arg)),
        ("rust-significant-drop-tightening".to_owned(), message_only(facts::significant_drop_tightening)),
        ("rust-assert-is-empty".to_owned(), message_only(facts::assert_is_empty)),
    ]
}
