//! The factories of the eslint checks.

use crate::domain::checks::eslint::caught::{CaughtErrorMessages, PreserveCaughtErrorCheck};
use crate::domain::checks::eslint::errors::{CatchParameterAssignCheck, PromiseRejectCheck};
use crate::domain::checks::eslint::functions::{
    InnerDeclarationsCheck, PreferRestParamsCheck, SetterReturnCheck,
};
use crate::domain::checks::eslint::negation::UnsafeNegationCheck;
use crate::domain::checks::eslint::optional_chaining::UnsafeOptionalChainingCheck;
use crate::domain::checks::eslint::strict::{
    STRICT_MESSAGE_KEYS, StrictDirectiveCheck, StrictMode,
};
use crate::domain::checks::eslint::unused::{UnusedExpressionsCheck, UnusedExpressionsOptions};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;

const MESSAGE: &str = "message";

/// A factory of a check whose only parameter is its message.
fn message_only<C: RuleCheck + 'static>(build: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(build(body.required(MESSAGE)?))))
    })
}

fn unit(check: impl RuleCheck + 'static) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn flag(body: &RuleBody, key: &str) -> Result<bool, BodyError> {
    body.boolean_or(key, false)
}

fn unsafe_negation(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(UnsafeNegationCheck::new(
        flag(body, "enforce-for-ordering-relations")?,
        body.required(MESSAGE)?,
    ))
}

fn inner_declarations(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(InnerDeclarationsCheck::new(
        body.string("declarations")?.as_deref() == Some("both"),
        body.string("block-scoped-functions")?.as_deref() == Some("allow"),
        body.required(MESSAGE)?,
    ))
}

fn unsafe_optional_chaining(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(UnsafeOptionalChainingCheck::new(
        flag(body, "disallow-arithmetic-operators")?,
        body.required(MESSAGE)?,
        body.required("arithmetic-message")?,
    ))
}

fn promise_reject(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(PromiseRejectCheck::new(
        flag(body, "allow-empty-reject")?,
        body.required(MESSAGE)?,
    ))
}

fn unused_expressions(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let options = UnusedExpressionsOptions {
        allow_short_circuit: flag(body, "allow-short-circuit")?,
        allow_ternary: flag(body, "allow-ternary")?,
        allow_tagged_templates: flag(body, "allow-tagged-templates")?,
        enforce_for_jsx: flag(body, "enforce-for-jsx")?,
        ignore_directives: flag(body, "ignore-directives")?,
    };
    unit(UnusedExpressionsCheck::new(
        options,
        body.required(MESSAGE)?,
    ))
}

fn preserve_caught_error(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let messages = CaughtErrorMessages {
        missing_cause: body.required("missing-cause-message")?,
        partial: body.required("partial-message")?,
        missing_parameter: body.required("missing-parameter-message")?,
        incorrect_cause: body.required("incorrect-cause-message")?,
    };
    unit(PreserveCaughtErrorCheck::new(
        flag(body, "require-catch-parameter")?,
        messages,
    ))
}

fn strict_directive(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mut messages = BTreeMap::new();
    for (id, key) in STRICT_MESSAGE_KEYS {
        messages.insert(id.to_owned(), body.required(key)?);
    }
    let name = body.required("mode")?;
    let mode = StrictMode::named(&name)
        .ok_or_else(|| BodyError::Invalid(format!("mode: unknown mode {name}")))?;
    unit(StrictDirectiveCheck::new(mode, messages))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "node-unsafe-negation".to_owned(),
            CheckFactory::new(unsafe_negation),
        ),
        (
            "node-prefer-rest-params".to_owned(),
            message_only(PreferRestParamsCheck::new),
        ),
        (
            "node-no-setter-return".to_owned(),
            message_only(SetterReturnCheck::new),
        ),
        (
            "node-catch-parameter-assign".to_owned(),
            message_only(CatchParameterAssignCheck::new),
        ),
        (
            "node-strict-directive".to_owned(),
            CheckFactory::new(strict_directive),
        ),
        (
            "node-preserve-caught-error".to_owned(),
            CheckFactory::new(preserve_caught_error),
        ),
        (
            "node-prefer-promise-reject-errors".to_owned(),
            CheckFactory::new(promise_reject),
        ),
        (
            "node-no-unused-expressions".to_owned(),
            CheckFactory::new(unused_expressions),
        ),
        (
            "node-no-unsafe-optional-chaining".to_owned(),
            CheckFactory::new(unsafe_optional_chaining),
        ),
        (
            "node-no-inner-declarations".to_owned(),
            CheckFactory::new(inner_declarations),
        ),
    ])
}
