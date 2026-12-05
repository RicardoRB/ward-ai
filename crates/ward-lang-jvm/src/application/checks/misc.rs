//! The factories of the checks of format templates, log messages, pure calls and test methods.
use super::targets::{hits, spans};
use super::typed::call_finder;
use crate::domain::checks::anonymous_methods;
use crate::domain::checks::functional_interface;
use crate::domain::checks::junit_checks;
use crate::domain::checks::misc_checks as misc;
use crate::domain::checks::pure_calls;
use crate::domain::checks::unlock_checks;
use crate::domain::checks::unreferenced;
use crate::domain::checks::unwritten_public_field::UnwrittenPublicField;
use crate::domain::checks::wildcard_checks;
use crate::domain::checks::support::{FindCheck, TypedCheck, TypedHitCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("lenient-format".to_owned(), hits(misc::lenient_need, misc::lenient_format)),
        (
            "varargs-conditional".to_owned(),
            spans(misc::conditional_need, misc::varargs_conditional),
        ),
        (
            "invalid-log-message-format".to_owned(),
            hits(misc::log_need, misc::invalid_log_message_format),
        ),
        (
            "joda-to-self".to_owned(),
            spans(crate::domain::checks::call_match::need, pure_calls::joda_to_self),
        ),
        ("ignored-pure-call".to_owned(), CheckFactory::new(ignored_pure_call)),
        (
            "uncallable-anonymous-method".to_owned(),
            spans(anonymous_methods::need, anonymous_methods::uncallable_anonymous_method),
        ),
        (
            "functional-interface-method-changed".to_owned(),
            spans(
                functional_interface::need,
                functional_interface::functional_interface_method_changed,
            ),
        ),
        ("unlock-without-lock".to_owned(), CheckFactory::new(unlock_without_lock)),
        (
            "unsafe-wildcard".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
                    body.required("message")?,
                    wildcard_checks::unsafe_wildcard(),
                ))))
            }),
        ),
        ("unreferenced-name".to_owned(), CheckFactory::new(unreferenced_name)),
        (
            "unwritten-public-field".to_owned(),
            CheckFactory::new(unwritten_public_field),
        ),
        (
            "unit-test-missing-annotation".to_owned(),
            CheckFactory::new(missing_annotation),
        ),
    ])
}

fn unwritten_public_field(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Project(Box::new(UnwrittenPublicField::new(
        body.required("message")?,
    ))))
}

fn ignored_pure_call(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = pure_calls::ignored_pure_call(call_finder(body)?);
    let check = TypedCheck::new(
        body.required("message")?,
        crate::domain::checks::call_match::need(),
        find,
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn missing_annotation(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let source = body.required("class-pattern")?;
    let pattern = JavaRegex::new(&source)
        .map_err(|error| BodyError::Invalid(format!("class-pattern: {}", error.reason())))?;
    let find = junit_checks::unit_test_missing_annotation(
        pattern,
        body.boolean_or("junit4-only", false)?,
    );
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
        body.required("message")?,
        find,
    ))))
}

fn unreferenced_name(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let kotlin = body.string_or("dialect", "java")? == "kotlin";
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
        body.required("message")?,
        unreferenced::unreferenced_name(kotlin),
    ))))
}

fn unlock_without_lock(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = unlock_checks::unlock_without_lock(body.strings("types")?.into_iter().collect());
    Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
        body.required("message")?,
        unlock_checks::need(),
        find,
    ))))
}
