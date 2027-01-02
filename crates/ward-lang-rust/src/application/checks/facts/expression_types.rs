//! The checks on the type of an expression (#1280).
use super::super::factories::{message_only};
use crate::domain::fact_lints as facts;
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-cast-enum-truncation".to_owned(), message_only(facts::cast_enum_truncation)),
        ("rust-cast-lossless".to_owned(), message_only(facts::cast_lossless)),
        ("rust-cast-ptr-alignment".to_owned(), message_only(facts::cast_ptr_alignment)),
        ("rust-cast-slice-different-sizes".to_owned(), message_only(facts::cast_slice_different_sizes)),
        ("rust-cloned-instead-of-copied".to_owned(), message_only(facts::cloned_instead_of_copied)),
        ("rust-drop-non-drop".to_owned(), message_only(facts::drop_non_drop)),
        ("rust-explicit-auto-deref".to_owned(), message_only(facts::explicit_auto_deref)),
        ("rust-flat-map-option".to_owned(), message_only(facts::flat_map_option)),
        ("rust-forget-non-drop".to_owned(), message_only(facts::forget_non_drop)),
        ("rust-ignored-unit-patterns".to_owned(), message_only(facts::ignored_unit_patterns)),
        ("rust-implicit-clone".to_owned(), message_only(facts::implicit_clone)),
        ("rust-inefficient-to-string".to_owned(), message_only(facts::inefficient_to_string)),
        ("rust-large-enum-variant".to_owned(), message_only(facts::large_enum_variant)),
        ("rust-large-types-passed-by-value".to_owned(), message_only(facts::large_types_passed_by_value)),
        ("rust-match-wildcard-for-single-variants".to_owned(), message_only(facts::match_wildcard_for_single_variants)),
        ("rust-missing-trait-methods".to_owned(), message_only(facts::missing_trait_methods)),
    ]
}
