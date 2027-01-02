//! The checks on expressions the compiler types (#1281).
use super::super::factories::{message_only};
use crate::domain::fact_lints as facts;
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-mut-mutex-lock".to_owned(), message_only(facts::mut_mutex_lock)),
        ("rust-needless-borrow".to_owned(), message_only(facts::needless_borrow)),
        ("rust-needless-nonzero-get".to_owned(), message_only(facts::needless_nonzero_get)),
        ("rust-needless-option-as-deref".to_owned(), message_only(facts::needless_option_as_deref)),
        ("rust-pattern-type-mismatch".to_owned(), message_only(facts::pattern_type_mismatch)),
        ("rust-ref-binding-to-reference".to_owned(), message_only(facts::ref_binding_to_reference)),
        ("rust-renamed-function-params".to_owned(), message_only(facts::renamed_function_params)),
        ("rust-result-large-err".to_owned(), message_only(facts::result_large_err)),
        ("rust-stable-sort-primitive".to_owned(), message_only(facts::stable_sort_primitive)),
        ("rust-suspicious-to-owned".to_owned(), message_only(facts::suspicious_to_owned)),
        ("rust-type-id-on-box".to_owned(), message_only(facts::type_id_on_box)),
        ("rust-unnecessary-debug-formatting".to_owned(), message_only(facts::unnecessary_debug_formatting)),
        ("rust-unnecessary-fallible-conversions".to_owned(), message_only(facts::unnecessary_fallible_conversions)),
        ("rust-unnecessary-to-owned".to_owned(), message_only(facts::unnecessary_to_owned)),
        ("rust-useless-asref".to_owned(), message_only(facts::useless_asref)),
        ("rust-zst-offset".to_owned(), message_only(facts::zst_offset)),
    ]
}
