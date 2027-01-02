//! The factories of the checks on single statements and expressions of Java.
use crate::domain::checks::casts::record_pattern_types;
use crate::domain::checks::declarations::main_methods;
use crate::domain::checks::expressions::inner_assignments;
use crate::domain::checks::expressions::lambda_returns;
use crate::domain::checks::layout::enum_semicolons;
use crate::domain::checks::modifiers::pattern_finals;
use crate::domain::checks::nullness::redundant_null_check;
use crate::domain::checks::unused::unused_parameters;
use super::typed::{Plain, plain};
use crate::domain::checks::exceptions::catch_throws;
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
            pattern_finals::unfinal_pattern_variable,
        ),
        ("enum-semicolon-only", enum_semicolons::enum_semicolon_only),
        ("inner-assignment", inner_assignments::inner_assignment),
        ("main-method", main_methods::main_method),
        ("redundant-null-check", redundant_null_check::redundant_null_check),
        ("block-lambda-return", lambda_returns::block_lambda_return),
        (
            "unused-catch-parameter",
            unused_parameters::unused_catch_parameter,
        ),
        ("unused-try-resource", unused_parameters::unused_try_resource),
        (
            "unused-lambda-parameter",
            unused_parameters::unused_lambda_parameter,
        ),
    ];
    let mut all: BTreeMap<String, CheckFactory> = table
        .into_iter()
        .map(|(name, build)| (name.to_owned(), plain(build)))
        .collect();
    all.insert(
        "record-pattern-type-arguments".to_owned(),
        plain(record_pattern_types::record_pattern_type_arguments),
    );
    all
}
