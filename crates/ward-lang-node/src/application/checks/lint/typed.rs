//! The factories of the lint checks that read the type facts.

use crate::domain::checks::lint::{
    AwaitThenableCheck, BaseToStringCheck, EnumComparisonCheck, FloatingPromiseCheck,
    MisusedPromiseCheck, NoArrayDeleteCheck, NoForInArrayCheck, OnlyThrowErrorCheck, OperandPolicy,
    RestrictOperandsCheck, RestrictTemplateCheck, TemplatePolicy, Typed, TypedFind,
    UnaryMinusCheck, UnboundMethodCheck, UnnecessaryAssertionCheck, UnsafeAnyCheck, UnsafeSite,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

fn typed(find: impl TypedFind + 'static) -> BuiltCheck {
    BuiltCheck::Unit(Box::new(Typed::new(find)))
}

/// A factory of a typed check whose only parameter is its message.
fn message_only<F: TypedFind + 'static>(build: fn(String) -> F) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| Ok(typed(build(body.required("message")?))))
}

/// A factory of the `no-unsafe-*` check of `site`.
fn unsafe_any(site: UnsafeSite) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(typed(UnsafeAnyCheck::new(site, body.required("message")?)))
    })
}

fn await_thenable(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(typed(AwaitThenableCheck::new(
        body.boolean_or("allow-mixed-promise-arrays", false)?,
        body.required("message")?,
    )))
}

fn misused_promises(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(typed(MisusedPromiseCheck::new(
        body.boolean_or("checks-conditionals", true)?,
        body.boolean_or("checks-spreads", true)?,
        body.boolean_or("checks-void-return", true)?,
        body.required("message")?,
    )))
}

fn only_throw_error(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(typed(OnlyThrowErrorCheck::new(
        body.boolean_or("allow-rethrowing", true)?,
        body.boolean_or("allow-throwing-any", true)?,
        body.boolean_or("allow-throwing-unknown", true)?,
        body.optional_strings("allow")?,
        body.required("message")?,
    )))
}

fn restrict_operands(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let policy = OperandPolicy {
        allow_any: body.boolean_or("allow-any", true)?,
        allow_boolean: body.boolean_or("allow-boolean", true)?,
        allow_nullish: body.boolean_or("allow-nullish", true)?,
        allow_number_and_string: body.boolean_or("allow-number-and-string", true)?,
        allow_regexp: body.boolean_or("allow-regexp", true)?,
        skip_compound: body.boolean_or("skip-compound-assignments", false)?,
    };
    Ok(typed(RestrictOperandsCheck::new(
        policy,
        body.required("message")?,
    )))
}

fn restrict_template(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let policy = TemplatePolicy {
        allow_any: body.boolean_or("allow-any", true)?,
        allow_array: body.boolean_or("allow-array", false)?,
        allow_boolean: body.boolean_or("allow-boolean", true)?,
        allow_nullish: body.boolean_or("allow-nullish", true)?,
        allow_number: body.boolean_or("allow-number", true)?,
        allow_regexp: body.boolean_or("allow-regexp", true)?,
        allow_never: body.boolean_or("allow-never", false)?,
        allowed_types: body.optional_strings("allow")?,
    };
    Ok(typed(RestrictTemplateCheck::new(
        policy,
        body.required("message")?,
    )))
}

fn floating_promises(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(typed(FloatingPromiseCheck::new(
        body.boolean_or("ignore-void", true)?,
        body.boolean_or("ignore-iife", false)?,
        body.required("message")?,
    )))
}

/// The typed checks by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "node-await-thenable".to_owned(),
            CheckFactory::new(await_thenable),
        ),
        (
            "node-unbound-method".to_owned(),
            message_only(UnboundMethodCheck::new),
        ),
        (
            "node-no-base-to-string".to_owned(),
            message_only(BaseToStringCheck::new),
        ),
        (
            "node-no-unsafe-enum-comparison".to_owned(),
            message_only(EnumComparisonCheck::new),
        ),
        (
            "node-no-for-in-array".to_owned(),
            message_only(NoForInArrayCheck::new),
        ),
        (
            "node-no-array-delete".to_owned(),
            message_only(NoArrayDeleteCheck::new),
        ),
        (
            "node-no-floating-promises".to_owned(),
            CheckFactory::new(floating_promises),
        ),
        (
            "node-no-misused-promises".to_owned(),
            CheckFactory::new(misused_promises),
        ),
        (
            "node-only-throw-error".to_owned(),
            CheckFactory::new(only_throw_error),
        ),
        (
            "node-no-unsafe-assignment".to_owned(),
            unsafe_any(UnsafeSite::Assignment),
        ),
        (
            "node-no-unsafe-call".to_owned(),
            unsafe_any(UnsafeSite::Call),
        ),
        (
            "node-no-unsafe-member-access".to_owned(),
            unsafe_any(UnsafeSite::Member),
        ),
        (
            "node-no-unsafe-return".to_owned(),
            unsafe_any(UnsafeSite::Return),
        ),
        (
            "node-no-unsafe-argument".to_owned(),
            unsafe_any(UnsafeSite::Argument),
        ),
        (
            "node-no-unsafe-unary-minus".to_owned(),
            message_only(UnaryMinusCheck::new),
        ),
        (
            "node-restrict-plus-operands".to_owned(),
            CheckFactory::new(restrict_operands),
        ),
        (
            "node-restrict-template-expressions".to_owned(),
            CheckFactory::new(restrict_template),
        ),
        (
            "node-no-unnecessary-type-assertion".to_owned(),
            message_only(UnnecessaryAssertionCheck::new),
        ),
    ])
}
