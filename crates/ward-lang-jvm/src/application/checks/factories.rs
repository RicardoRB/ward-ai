//! The ways a body of a rule becomes the factory of a check, which the subjects share.
use crate::domain::checks::finder_checks::{
    Find, FindBoxed, FindCheck, TypedCheck, TypedFind, TypedHitCheck, TypedHitFind,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::FactNeed;

/// A check that a body configures with its message alone.
pub(super) type Plain = (&'static str, fn() -> FindBoxed);

/// A check name, the body key holding its limit, and the finder built from it.
pub(super) type Limited = (&'static str, &'static str, fn(usize) -> FindBoxed);

pub(super) fn plain(build: fn() -> FindBoxed) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = FindCheck::new(body.required("message")?, build());
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

/// The factories of a table of plain checks.
pub(super) fn plain_table(table: &[Plain]) -> BTreeMap<String, CheckFactory> {
    table
        .iter()
        .map(|(name, build)| ((*name).to_owned(), plain(*build)))
        .collect()
}

/// The checks of a plain table, and those of a table of low-certainty ones.
pub(super) fn plain_and_low(plain_table: &[Plain], low_table: &[Plain]) -> BTreeMap<String, CheckFactory> {
    let mut all: BTreeMap<String, CheckFactory> = plain_table
        .iter()
        .map(|(name, build)| ((*name).to_owned(), plain(*build)))
        .collect();
    all.extend(
        low_table
            .iter()
            .map(|(name, build)| ((*name).to_owned(), low(*build))),
    );
    all
}

/// A check over a finder; a body with `certainty = "low"` reports every finding with low certainty.
pub(super) fn built(body: &RuleBody, find: FindBoxed) -> Result<BuiltCheck, BodyError> {
    let check = FindCheck::new(body.required("message")?, find);
    let check = match body.string_or("certainty", "high")?.as_str() {
        "high" => check,
        "low" => check.low(),
        other => {
            return Err(BodyError::Invalid(format!(
                "certainty must be high or low, not {other}"
            )));
        }
    };
    Ok(BuiltCheck::Unit(Box::new(check)))
}

/// A check over a finder that reports with high certainty whatever the body says.
pub(super) fn find_check(body: &RuleBody, find: FindBoxed) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(body.required("message")?, find))))
}

/// The factory of a plain check that does not read `certainty`.
pub(super) fn unmarked(find: fn() -> FindBoxed) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| find_check(body, find()))
}

pub(super) fn with_limit(key: &'static str, build: fn(usize) -> FindBoxed) -> CheckFactory {
    stating_limit(key, build, |limit| limit)
}

/// `with_limit`, with `{max}` in the message standing for what `stated` makes of the limit.
pub(super) fn stating_limit(
    key: &'static str,
    build: fn(usize) -> FindBoxed,
    stated: fn(usize) -> usize,
) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let max = body.integer(key)?;
        let message = body.required("message")?.replace("{max}", &stated(max).to_string());
        Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
            message,
            build(max),
        ))))
    })
}

/// The factories of a table of finders that report with the rule's message.
pub(super) fn message_table(table: &[(&str, Find)]) -> BTreeMap<String, CheckFactory> {
    table
        .iter()
        .map(|(name, find)| ((*name).to_owned(), message_only(*find)))
        .collect()
}

fn message_only(find: Find) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = FindCheck::new(body.required("message")?, Box::new(find));
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

pub(super) fn typed_finder(need: fn() -> FactNeed, build: fn() -> TypedFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| -> Result<BuiltCheck, BodyError> {
        Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
            body.required("message")?,
            need(),
            build(),
        ))))
    })
}

pub(super) fn hit_finder(need: fn() -> FactNeed, build: fn() -> TypedHitFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| -> Result<BuiltCheck, BodyError> {
        Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
            body.required("message")?,
            need(),
            build(),
        ))))
    })
}

pub(super) fn compile(source: &str, key: &str) -> Result<JavaRegex, BodyError> {
    JavaRegex::new(source).map_err(|e| BodyError::Invalid(format!("{key}: {}", e.reason())))
}

pub(super) fn compiled(key: &str, source: &str) -> Result<JavaRegex, BodyError> {
    JavaRegex::new(source).map_err(|error| BodyError::Invalid(format!("{key}: {}", error.reason())))
}

/// A check whose finder decides from a name as written, so it reports with low certainty.
pub(super) fn low(build: fn() -> FindBoxed) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = FindCheck::new(body.required("message")?, build()).low();
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

pub(super) fn optional(body: &RuleBody, key: &str) -> Result<Option<JavaRegex>, BodyError> {
    let source = body.string_or(key, "")?;
    if source.is_empty() { Ok(None) } else { compile(&source, key).map(Some) }
}

pub(super) fn pattern_or(body: &RuleBody, key: &str, fallback: &str) -> Result<JavaRegex, BodyError> {
    let source = body.string_or(key, fallback)?;
    JavaRegex::new(&source).map_err(|error| BodyError::Invalid(format!("'{key}': {error}")))
}

pub(super) fn unset_pattern(body: &RuleBody, key: &str) -> Result<Option<JavaRegex>, BodyError> {
    let source = body.string_or(key, "")?;
    if source.is_empty() {
        return Ok(None);
    }
    compiled(key, &source).map(Some)
}
