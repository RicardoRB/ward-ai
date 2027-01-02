//! The factories of the checks on single statements and expressions of Java.
use super::typed::{Plain, plain};
use crate::domain::checks::{exceptions::catch_throws, style_checks};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let table: [Plain; 11] = [
        (
            "exception-throw-without-context",
            catch_throws::exception_throw_without_context,
        ),
        (
            "cause-message-of-same-type",
            catch_throws::cause_message_of_same_type,
        ),
        (
            "unfinal-pattern-variable",
            style_checks::unfinal_pattern_variable,
        ),
        ("enum-semicolon-only", style_checks::enum_semicolon_only),
        ("inner-assignment", style_checks::inner_assignment),
        ("main-method", style_checks::main_method),
        ("redundant-null-check", style_checks::redundant_null_check),
        ("block-lambda-return", style_checks::block_lambda_return),
        (
            "unused-catch-parameter",
            style_checks::unused_catch_parameter,
        ),
        ("unused-try-resource", style_checks::unused_try_resource),
        (
            "unused-lambda-parameter",
            style_checks::unused_lambda_parameter,
        ),
    ];
    let mut all: BTreeMap<String, CheckFactory> = table
        .into_iter()
        .map(|(name, build)| (name.to_owned(), plain(build)))
        .collect();
    all.insert(
        "record-pattern-type-arguments".to_owned(),
        plain(style_checks::record_pattern_type_arguments),
    );
    all
}
