//! Builds the Kotlin checks of the `tree` family from their rule bodies.
use crate::domain::checks::kotlin::tree::{
    LoopJumpCheck, MayBeConstCheck, ReturnCountCheck, SpreadOperatorCheck, UnnecessaryApplyCheck,
    UtilityClassCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

/// The jumps a loop may have when the rule sets no `max`.
const DEFAULT_JUMPS: usize = 1;
/// The returns a function may have when the rule sets no `max`.
const DEFAULT_RETURNS: usize = 2;

fn may_be_const(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let message = body.required("message")?;
    Ok(BuiltCheck::Unit(Box::new(MayBeConstCheck { message })))
}

fn unnecessary_apply(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let message = body.required("message")?;
    Ok(BuiltCheck::Unit(Box::new(UnnecessaryApplyCheck {
        message,
    })))
}

fn spread_operator(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let message = body.required("message")?;
    Ok(BuiltCheck::Unit(Box::new(SpreadOperatorCheck { message })))
}

fn utility_class(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let message = body.required("message")?;
    Ok(BuiltCheck::Unit(Box::new(UtilityClassCheck { message })))
}

fn loop_jumps(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = LoopJumpCheck {
        message: body.required("message")?,
        max: body.integer_or("max", DEFAULT_JUMPS)?,
    };
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn return_count(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = ReturnCountCheck {
        message: body.required("message")?,
        max: body.integer_or("max", DEFAULT_RETURNS)?,
    };
    Ok(BuiltCheck::Unit(Box::new(check)))
}

/// The checks of this family, by name.
pub(crate) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "kotlin-may-be-const".to_owned(),
            CheckFactory::new(may_be_const),
        ),
        (
            "kotlin-unnecessary-apply".to_owned(),
            CheckFactory::new(unnecessary_apply),
        ),
        (
            "kotlin-spread-operator".to_owned(),
            CheckFactory::new(spread_operator),
        ),
        (
            "kotlin-utility-class".to_owned(),
            CheckFactory::new(utility_class),
        ),
        (
            "kotlin-loop-jumps".to_owned(),
            CheckFactory::new(loop_jumps),
        ),
        (
            "kotlin-return-count".to_owned(),
            CheckFactory::new(return_count),
        ),
    ])
}
