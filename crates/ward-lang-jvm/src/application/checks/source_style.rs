//! The factories of the checks on switch forms, declarations, expressions and comments that the
//! syntax tree of one file decides.
use super::typed::{Plain, plain_and_low};
use crate::domain::checks::{
    concurrency::cancel_checks, layout::comment_style, classes::declaration_style, equality::equals_null, expressions::expression_style, numbers::literal_values, control_flow::loop_concatenation, strings::own_case_conversions, resources::resource_copies, concurrency::shared_maps, classes::subclass_initialization, tests::swallowed_fail, switches::switch_style,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

const PLAIN: [Plain; 28] = [
    ("equals-broken-for-null", equals_null::equals_broken_for_null),
    ("concatenation-in-loop", loop_concatenation::concatenation_in_loop),
    ("fail-swallowed-by-throwable", swallowed_fail::fail_swallowed_by_throwable),
    ("use-enhanced-switch", switch_style::use_enhanced_switch),
    ("traditional-switch-expression", switch_style::traditional_switch_expression),
    ("when-should-be-used", switch_style::when_should_be_used),
    ("class-initialization-deadlock", subclass_initialization::class_initialization_deadlock),
    ("missing-null-case-in-switch", switch_style::missing_null_case_in_switch),
    ("at-least-one-constructor", declaration_style::at_least_one_constructor),
    ("avoid-field-name-matching-method-name", declaration_style::avoid_field_name_matching_method_name),
    ("unnecessary-permits-clause", declaration_style::unnecessary_permits_clause),
    ("interface-with-only-statics", declaration_style::interface_with_only_statics),
    ("non-final-static-field", declaration_style::non_final_static_field),
    ("redundant-override", declaration_style::redundant_override),
    ("unnecessary-final", declaration_style::unnecessary_final),
    ("comment-default-access-modifier", declaration_style::comment_default_access_modifier),
    ("modified-control-variable", expression_style::modified_control_variable),
    ("operator-precedence", expression_style::operator_precedence),
    ("complex-boolean-constant", expression_style::complex_boolean_constant),
    ("string-concat-to-text-block", expression_style::string_concat_to_text_block),
    ("pattern-matching-instanceof", expression_style::pattern_matching_instanceof),
    ("self-set", expression_style::self_set),
    ("inexact-decimal-argument", literal_values::inexact_decimal_argument),
    ("case-without-locale", own_case_conversions::case_without_locale),
    ("trailing-comment", comment_style::trailing_comment),
    ("almost-javadoc", comment_style::almost_javadoc),
    ("argument-trailing-comment", comment_style::argument_trailing_comment),
    ("newline-at-end-of-file", comment_style::newline_at_end_of_file),
];

/// Checks that decide from a name as written, so they report with low certainty.
const NAMED: [Plain; 9] = [
    ("interrupting-cancel", cancel_checks::interrupting_cancel),
    ("thread-local-usage", declaration_style::thread_local_usage),
    ("do-not-use-threads", declaration_style::do_not_use_threads),
    ("use-concurrent-hash-map", shared_maps::use_concurrent_hash_map),
    ("jdk-obsolete", declaration_style::jdk_obsolete),
    ("hash-code-in-objects-hash", expression_style::hash_code_in_objects_hash),
    ("throw-specific-exceptions", expression_style::throw_specific_exceptions),
    ("catch-fail", expression_style::catch_fail),
    ("copied-resource", resource_copies::copied_resource),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    plain_and_low(&PLAIN, &NAMED)
}
