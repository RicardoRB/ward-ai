//! The factories of the statement checks.
use crate::domain::checks::classes::{DupeClassMembersCheck, UnusedPrivateMembersCheck};
use crate::domain::checks::expressions::{
    DupeElseIfCheck, OverloadGroupingCheck, StringConcatCheck, UselessConstructorCheck,
};
use crate::domain::checks::modules::{
    ConstantClampCheck, ConstructorGroupCheck, GlobalDirnameFilenameCheck, UselessEmptyExportCheck,
};
use crate::domain::checks::sequence::{Reported, SiblingSequenceCheck};
use crate::domain::checks::swallowed_error::SwallowedErrorCheck;
use crate::domain::checks::statements::{
    ConfusingLabelsCheck, ConstructorReturnCheck, ElseAfterJumpCheck, ExtraLabelCheck,
    FinallyReturnCheck, IllegalTokenCheck, OneStatementPerLineCheck, UnexpectedMultilineCheck,
    UnsafeFinallyCheck, UnusedInstantiationCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::{RuleCheck, Shape};
use ward_analysis_engine::domain::regex::JavaRegex;

/// A factory of a check whose only parameter is its message.
fn message_only<C: RuleCheck + 'static>(build: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(build(body.required("message")?))))
    })
}

fn confusing_labels(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(ConfusingLabelsCheck::new(
        body.optional_strings("allowed-labels")?,
        body.required("message")?,
    ))))
}

fn else_after_jump(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mut jumps = body.optional_strings("jumps")?;
    if jumps.is_empty() {
        jumps = ["returnStatement", "throwStatement"].map(str::to_owned).into();
    }
    Ok(BuiltCheck::Unit(Box::new(ElseAfterJumpCheck::new(
        body.boolean_or("allow-else-if", true)?,
        jumps,
        body.required("message")?,
    ))))
}

fn illegal_token(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let format = body.required("format")?;
    let pattern = if body.boolean_or("ignore-case", false)? {
        format!("(?i){format}")
    } else {
        format
    };
    let format = JavaRegex::new(&pattern)
        .map_err(|error| BodyError::Invalid(format!("format: {}", error.reason())))?;
    Ok(BuiltCheck::Unit(Box::new(IllegalTokenCheck::new(
        body.optional_strings("tokens")?,
        format,
        body.required("message")?,
    ))))
}

fn shapes(body: &RuleBody, key: &str) -> Result<Vec<Shape>, BodyError> {
    body.strings(key)?
        .iter()
        .map(|text| Shape::parse(text).map_err(BodyError::Invalid))
        .collect()
}

fn sibling_sequence(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let reported = match body.string("report")?.as_deref() {
        None | Some("then") => Reported::Then,
        Some("first") => Reported::First,
        Some(other) => return Err(BodyError::Invalid(format!("report must be first or then, not {other}"))),
    };
    Ok(BuiltCheck::Unit(Box::new(SiblingSequenceCheck::new(
        body.strings("kinds")?,
        shapes(body, "first")?,
        shapes(body, "then")?,
        body.boolean_or("adjacent", false)?,
        reported,
        body.required("message")?,
    ))))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("node-sibling-sequence".to_owned(), CheckFactory::new(sibling_sequence)),
        (
            "node-no-swallowed-error".to_owned(),
            message_only(SwallowedErrorCheck::new),
        ),
        (
            "node-no-dupe-class-members".to_owned(),
            message_only(DupeClassMembersCheck::new),
        ),
        (
            "node-no-unused-private-class-members".to_owned(),
            CheckFactory::new(|_: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(UnusedPrivateMembersCheck)))
            }),
        ),
        (
            "node-no-dupe-else-if".to_owned(),
            message_only(DupeElseIfCheck::new),
        ),
        (
            "node-useless-constructor".to_owned(),
            message_only(UselessConstructorCheck::new),
        ),
        (
            "node-overload-grouping".to_owned(),
            message_only(OverloadGroupingCheck::new),
        ),
        (
            "node-string-concat".to_owned(),
            message_only(StringConcatCheck::new),
        ),
        (
            "node-constant-clamp".to_owned(),
            message_only(ConstantClampCheck::new),
        ),
        (
            "node-constructor-group".to_owned(),
            message_only(ConstructorGroupCheck::new),
        ),
        (
            "node-no-global-dirname-filename".to_owned(),
            message_only(GlobalDirnameFilenameCheck::new),
        ),
        (
            "node-no-useless-empty-export".to_owned(),
            message_only(UselessEmptyExportCheck::new),
        ),
        (
            "node-confusing-labels".to_owned(),
            CheckFactory::new(confusing_labels),
        ),
        (
            "node-else-after-jump".to_owned(),
            CheckFactory::new(else_after_jump),
        ),
        (
            "node-illegal-token".to_owned(),
            CheckFactory::new(illegal_token),
        ),
        (
            "node-no-extra-label".to_owned(),
            message_only(ExtraLabelCheck::new),
        ),
        (
            "node-no-constructor-return".to_owned(),
            message_only(ConstructorReturnCheck::new),
        ),
        (
            "node-no-unexpected-multiline".to_owned(),
            CheckFactory::new(|_: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(UnexpectedMultilineCheck)))
            }),
        ),
        (
            "node-finally-return".to_owned(),
            message_only(FinallyReturnCheck::new),
        ),
        (
            "node-one-statement-per-line".to_owned(),
            message_only(OneStatementPerLineCheck::new),
        ),
        (
            "node-no-unused-instantiation".to_owned(),
            message_only(UnusedInstantiationCheck::new),
        ),
        (
            "node-unsafe-finally".to_owned(),
            message_only(UnsafeFinallyCheck::new),
        ),
    ])
}
