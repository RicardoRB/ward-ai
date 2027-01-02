//! The factories of the tests checks.
use super::factories::{Plain, built, message_only, plain_table, with_limit};
use crate::domain::checks::finder_checks::{Find, FindCheck, TypedCheck};
use crate::domain::checks::tests::{
    assert_types, cannot_mock_method, detached_tests, enclosed_runners, junit_annotations, junit_checks,
    junit_serial, swallowed_fail, test_assertions, test_bodies,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

const PLAIN: [Plain; 10] = [
    ("assert-throws-multiple-statements", test_assertions::assert_throws_multiple_statements),
    ("assert-throws-block-to-expression", test_assertions::assert_throws_block_to_expression),
    ("truth-constant-asserts", test_assertions::truth_constant_asserts),
    ("fail-swallowed-by-throwable", swallowed_fail::fail_swallowed_by_throwable),
    ("junit3-test-not-run", junit_serial::junit3_test_not_run),
    ("junit-parameter-method", junit_serial::junit_parameter_method),
    ("incompatible-modifiers", junit_serial::incompatible_modifiers),
    ("detached-test-case", detached_tests::detached_test_case),
    ("wrong-test-annotation", junit_annotations::wrong_test_annotation),
    ("enclosed-runner-tests", enclosed_runners::enclosed_runner_tests),
];

const FINDS: [(&str, Find); 2] = [
    ("unit-test-without-assert", test_bodies::UNIT_TEST_WITHOUT_ASSERT),
    ("control-flow-in-test", test_bodies::CONTROL_FLOW_IN_TEST),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(FINDS
        .into_iter()
        .map(|(name, find)| (name.to_owned(), message_only(find))));
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("java-method-name".to_owned(), CheckFactory::new(method_name)),
        ("unit-test-missing-annotation".to_owned(), CheckFactory::new(missing_annotation)),
        (
            "serial-constructor".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    junit_serial::serial_constructor(body.required("mode")? == "externalizable"),
                )
            }),
        ),
        (
            "unit-test-lifecycle".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let find = junit_annotations::unit_test_lifecycle(
                    body.required("method")?,
                    body.strings("annotations")?.into_iter().collect(),
                    body.boolean_or("junit4-only", false)?,
                );
                built(body, find)
            }),
        ),
        (
            "cannot-mock-method".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(body.required("message")?, cannot_mock_method::need(), cannot_mock_method::mocked_final_or_static_method()))))
            }),
        ),
        ("incompatible-assert-arguments".to_owned(), CheckFactory::new(incompatible_assert_arguments)),
        ("truth-incompatible-type".to_owned(), CheckFactory::new(truth_incompatible)),
        ("unit-test-assert-count".to_owned(), with_limit("max", test_bodies::unit_test_assert_count)),
    ])
}

fn method_name(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = junit_checks::method_name(regex(body, "pattern")?);
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(body.required("message")?, find))))
}

fn regex(body: &RuleBody, key: &str) -> Result<JavaRegex, BodyError> {
    JavaRegex::new(&body.required(key)?).map_err(|error| BodyError::Invalid(format!("{key}: {}", error.reason())))
}

fn missing_annotation(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let pattern = regex(body, "class-pattern")?;
    let find = junit_checks::unit_test_missing_annotation(
        pattern,
        body.boolean_or("junit4-only", false)?,
    );
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
        body.required("message")?,
        find,
    ))))
}

fn incompatible_assert_arguments(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        assert_types::need(),
        assert_types::incompatible_arguments(body.strings("declaring-types")?, body.strings("names")?),
    ))))
}

fn truth_incompatible(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        assert_types::need(),
        assert_types::truth_incompatible(
            body.strings("declaring-types")?,
            body.strings("equality-names")?,
            body.strings("element-names")?,
        ),
    ))))
}
