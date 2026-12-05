//! The factories of the flow checks.

use crate::domain::checks::flow::{
    ArrayCallbackOptions, BiomeUnreachableSuperCheck, GetterReturnCheck,
    NodeArrayCallbackReturnCheck, NodeConstructorSuperCheck, NodeThisBeforeSuperCheck,
    NodeUnsafeValueCheck,
};
use crate::domain::flow::SafeMode;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::JavaRegex;

/// A factory of a check whose only parameter is its message.
fn message_only<C: RuleCheck + 'static>(build: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(build(body.required("message")?))))
    })
}

fn getter_return(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(GetterReturnCheck::new(
        body.boolean_or("allow-implicit", false)?,
        body.required("message")?,
    ))))
}

fn array_callback_return(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let options = ArrayCallbackOptions {
        allow_implicit: body.boolean_or("allow-implicit", false)?,
        check_for_each: body.boolean_or("check-for-each", false)?,
        allow_void: body.boolean_or("allow-void", false)?,
    };
    Ok(BuiltCheck::Unit(Box::new(
        NodeArrayCallbackReturnCheck::new(options, body.required("message")?),
    )))
}

fn constructor_super(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(NodeConstructorSuperCheck::new(
        body.required("message")?,
        body.required("duplicate-message")?,
    ))))
}

fn unsafe_value(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let argument = body.required("argument")?;
    let safe = body.required("safe")?;
    if argument != "first" && argument != "last" {
        return Err(BodyError::Invalid(
            "argument must be first or last".to_owned(),
        ));
    }
    let mode = match safe.as_str() {
        "markup" => SafeMode::Markup,
        "local-host" => SafeMode::LocalHost,
        _ => {
            return Err(BodyError::Invalid(
                "safe must be markup or local-host".to_owned(),
            ));
        }
    };
    let text = JavaRegex::new(&body.required("text")?)
        .map_err(|error| BodyError::Invalid(format!("text: {}", error.reason())))?;
    Ok(BuiltCheck::Unit(Box::new(NodeUnsafeValueCheck::new(
        text,
        argument == "first",
        mode,
        body.required("message")?,
    ))))
}

/// The factory of `node-unsafe-value`. It is not registered: without a port of the Java
/// `NodeProgramData` (the cross-function data that proves a value from a constant array safe) it
/// would report two passing fixtures, and the engine does not run its `DATAFLOW` and `TAINT` rules
/// yet.
#[must_use]
pub fn unsafe_value_factory() -> CheckFactory {
    CheckFactory::new(unsafe_value)
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "node-getter-return".to_owned(),
            CheckFactory::new(getter_return),
        ),
        (
            "node-array-callback-return".to_owned(),
            CheckFactory::new(array_callback_return),
        ),
        (
            "node-constructor-super".to_owned(),
            CheckFactory::new(constructor_super),
        ),
        (
            "node-no-this-before-super".to_owned(),
            message_only(NodeThisBeforeSuperCheck::new),
        ),
        (
            "node-unreachable-super".to_owned(),
            message_only(BiomeUnreachableSuperCheck::new),
        ),
    ])
}
