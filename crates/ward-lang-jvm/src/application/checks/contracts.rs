//! The factories of the checks on what a class declares together, on nullness annotations, on the
//! assertions of a test and on values a contract fixes.
use super::typed::{Plain, plain};
use crate::domain::checks::finder_checks::TypedCheck;
use crate::domain::checks::{dates::canonical_duration, classes::class_contracts, layout::package_location, nullness::nullness_markers, inheritance::return_contracts, tests::test_assertions, calls::typed_arguments, declarations::var_declarations};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 18] = [
    ("nullable-constructor", nullness_markers::nullable_constructor),
    ("nullable-primitive-array", nullness_markers::nullable_primitive_array),
    ("equals-missing-nullable", nullness_markers::equals_missing_nullable),
    ("parameter-missing-nullable", nullness_markers::parameter_missing_nullable),
    ("field-missing-nullable", nullness_markers::field_missing_nullable),
    ("void-missing-nullable", nullness_markers::void_missing_nullable),
    ("returns-null-collection", nullness_markers::returns_null_collection),
    ("input-stream-slow-multibyte-read", class_contracts::input_stream_slow_multibyte_read),
    ("override-throwable-to-string", class_contracts::override_throwable_to_string),
    ("equals-unsafe-cast", class_contracts::equals_unsafe_cast),
    ("assert-throws-multiple-statements", test_assertions::assert_throws_multiple_statements),
    ("assert-throws-block-to-expression", test_assertions::assert_throws_block_to_expression),
    ("truth-constant-asserts", test_assertions::truth_constant_asserts),
    ("self-always-returns-this", return_contracts::self_always_returns_this),
    ("cache-loader-null", return_contracts::cache_loader_null),
    ("var-with-primitive", var_declarations::var_with_primitive),
    ("canonical-duration", canonical_duration::canonical_duration),
    ("package-location", package_location::package_location),
];

fn typed(find: fn() -> crate::domain::checks::finder_checks::TypedFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| -> Result<BuiltCheck, BodyError> {
        Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(body.required("message")?, typed_arguments::need(), find()))))
    })
}

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all: BTreeMap<String, CheckFactory> =
        PLAIN.into_iter().map(|(name, build)| (name.to_owned(), plain(build))).collect();
    all.insert("null-optional".to_owned(), typed(typed_arguments::null_optional));
    all.insert("stream-to-iterable".to_owned(), typed(typed_arguments::stream_to_iterable));
    all.insert("return-missing-nullable".to_owned(), typed(nullness_markers::return_missing_nullable));
    all
}
