//! Builds the Kotlin checks of the `linter` family from their rule bodies. Every check of the
//! family takes only a `message`.
use crate::domain::checks::kotlin::linter::{
    BackingPropertyNamingCheck, ConsecutiveCommentsCheck, EmptyFileCheck, FilenameCheck,
    FunctionExpressionBodyCheck, KdocPlacementCheck, SingleLineBlockCommentCheck,
    StringTemplateCheck, TrailingLambdaParenthesesCheck, UnitReturnCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;

/// Builds a check from the `message` of a rule body.
type MessageCheck = fn(String) -> Box<dyn RuleCheck>;

const CHECKS: [(&str, MessageCheck); 10] = [
    ("kotlin-backing-property-naming", |message| {
        Box::new(BackingPropertyNamingCheck { message })
    }),
    ("kotlin-consecutive-comments", |message| {
        Box::new(ConsecutiveCommentsCheck { message })
    }),
    ("kotlin-empty-file", |message| {
        Box::new(EmptyFileCheck { message })
    }),
    ("kotlin-filename", |message| {
        Box::new(FilenameCheck { message })
    }),
    ("kotlin-function-expression-body", |message| {
        Box::new(FunctionExpressionBodyCheck { message })
    }),
    ("kotlin-kdoc-placement", |message| {
        Box::new(KdocPlacementCheck { message })
    }),
    ("kotlin-single-line-block-comment", |message| {
        Box::new(SingleLineBlockCommentCheck { message })
    }),
    ("kotlin-string-template", |message| {
        Box::new(StringTemplateCheck { message })
    }),
    ("kotlin-trailing-lambda-parentheses", |message| {
        Box::new(TrailingLambdaParenthesesCheck { message })
    }),
    ("kotlin-unit-return", |message| {
        Box::new(UnitReturnCheck { message })
    }),
];

/// The factory of the check that `build` makes from the rule's message.
fn factory(build: MessageCheck) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| -> Result<BuiltCheck, BodyError> {
        Ok(BuiltCheck::Unit(build(body.required("message")?)))
    })
}

/// The checks of this family, by name.
pub(crate) fn checks() -> BTreeMap<String, CheckFactory> {
    CHECKS
        .iter()
        .map(|(name, build)| ((*name).to_owned(), factory(*build)))
        .collect()
}
