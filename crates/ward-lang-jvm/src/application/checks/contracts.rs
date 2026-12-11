//! The factories of the checks on what a class declares together and on nullness annotations.
use super::typed::{Plain, plain};
use crate::domain::checks::{class_contracts, nullness_markers};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

const PLAIN: [Plain; 6] = [
    ("nullable-constructor", nullness_markers::nullable_constructor),
    ("nullable-primitive-array", nullness_markers::nullable_primitive_array),
    ("return-missing-nullable", nullness_markers::return_missing_nullable),
    ("input-stream-slow-multibyte-read", class_contracts::input_stream_slow_multibyte_read),
    ("override-throwable-to-string", class_contracts::override_throwable_to_string),
    ("equals-unsafe-cast", class_contracts::equals_unsafe_cast),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    PLAIN.into_iter().map(|(name, build)| (name.to_owned(), plain(build))).collect()
}
