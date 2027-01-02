//! The factories of the checks of format templates, log messages, pure calls and test methods.
use crate::domain::checks::calls::message_templates;
use crate::domain::checks::calls::varargs_conditional;
use super::targets::{hits, spans};
use super::typed::call_finder;
use crate::domain::checks::unused::anonymous_methods;
use crate::domain::checks::inheritance::functional_interface;
use crate::domain::checks::tests::junit_checks;

use crate::domain::checks::calls::pure_calls;
use crate::domain::checks::concurrency::unlock_checks;
use crate::domain::checks::fields::unwritten_public_field::UnwrittenPublicField;
use crate::domain::checks::nullness::wildcard_checks;
use crate::domain::checks::finder_checks::{FindCheck, TypedCheck, TypedHitCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("lenient-format".to_owned(), hits(message_templates::lenient_need, message_templates::lenient_format)),
        (
            "varargs-conditional".to_owned(),
            spans(varargs_conditional::conditional_need, varargs_conditional::varargs_conditional),
        ),
        (
            "invalid-log-message-format".to_owned(),
            hits(message_templates::log_need, message_templates::invalid_log_message_format),
        ),
        (
            "joda-to-self".to_owned(),
            spans(crate::domain::checks::calls::call_match::need, pure_calls::joda_to_self),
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
        ("java-method-name".to_owned(), CheckFactory::new(method_name)),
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
        crate::domain::checks::calls::call_match::need(),
        find,
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn regex(body: &RuleBody, key: &str) -> Result<JavaRegex, BodyError> {
    JavaRegex::new(&body.required(key)?).map_err(|error| BodyError::Invalid(format!("{key}: {}", error.reason())))
}

fn method_name(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = junit_checks::method_name(regex(body, "pattern")?);
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(body.required("message")?, find))))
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

fn unlock_without_lock(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = unlock_checks::unlock_without_lock(body.strings("types")?.into_iter().collect());
    Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
        body.required("message")?,
        unlock_checks::need(),
        find,
    ))))
}
