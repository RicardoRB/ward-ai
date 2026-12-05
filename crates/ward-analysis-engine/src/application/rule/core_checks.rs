//! The declarative checks that every language shares.
use super::body::{BodyError, RuleBody};
use super::generic::{filter, position, regex};
use super::registry::{BuiltCheck, CheckFactory, CheckProvider};
use crate::domain::check::{
    CountCheck, DepthCheck, IdentifierPatternCheck, ModifierTable, NameSite, RuleCheck, Target,
    TextMatchCheck, TextRule,
};
use crate::domain::regex::JavaRegex;
use std::collections::BTreeMap;

/// The shared checks: the generic kinds a rule body selects with `check = "<kind>"`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CoreCheckProvider;

fn unit(check: impl RuleCheck + 'static) -> BuiltCheck {
    BuiltCheck::Unit(Box::new(check))
}

fn factory(build: fn(&RuleBody) -> Result<BuiltCheck, BodyError>) -> CheckFactory {
    CheckFactory::new(build)
}

impl CheckProvider for CoreCheckProvider {
    fn name(&self) -> &str {
        "core"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        BTreeMap::from([
            ("text-pattern".to_owned(), factory(text_pattern)),
            ("count".to_owned(), factory(count)),
            ("depth".to_owned(), factory(depth)),
            ("identifier-pattern".to_owned(), factory(identifier_pattern)),
        ])
    }
}

fn pattern(body: &RuleBody, key: &str) -> Result<JavaRegex, BodyError> {
    regex(body, key)?.ok_or_else(|| body.required(key).err().unwrap_or(BodyError::WrongType))
}

fn count(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(CountCheck::new(
        filter(body, ModifierTable::none())?,
        body.strings("counted")?,
        body.optional_strings("skip")?,
        body.integer("max")?,
        body.required("message")?,
    )))
}

fn depth(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(DepthCheck::new(
        filter(body, ModifierTable::none())?,
        body.optional_strings("reset")?,
        body.integer("max")?,
        body.required("message")?,
    )))
}

fn identifier_pattern(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let name = NameSite {
        kind: body.required("name")?,
        skip: body.optional_strings("skip")?,
        position: position(body)?,
    };
    Ok(unit(IdentifierPatternCheck::new(
        filter(body, ModifierTable::none())?,
        name,
        pattern(body, "pattern")?,
        body.required("message")?,
        regex(body, "exempt-attribute")?,
    )))
}

fn target(value: &str) -> Result<Target, BodyError> {
    match value {
        "lines" => Ok(Target::Lines),
        "code" => Ok(Target::Code),
        "comments" => Ok(Target::Comments),
        "strings" => Ok(Target::Strings),
        "filename" => Ok(Target::Filename),
        "header" => Ok(Target::Header),
        _ => Err(BodyError::Invalid(
            "target must be lines, code, comments, strings, filename or header".to_owned(),
        )),
    }
}

fn text_pattern(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let required = body.boolean_or("required", false)?;
    let at_match = match body.string_or("position", "line")?.as_str() {
        "line" => false,
        "match" => true,
        _ => {
            return Err(BodyError::Invalid(
                "position must be line or match".to_owned(),
            ));
        }
    };
    let target = target(&body.required("target")?)?;
    if at_match && !matches!(target, Target::Lines | Target::Code) {
        return Err(BodyError::Invalid(
            "the match position needs the lines or code target".to_owned(),
        ));
    }
    let rule = TextRule {
        target,
        pattern: pattern(body, "pattern")?,
        required,
        limit: body.integer_or("limit", usize::from(required))?,
        header_lines: body.integer_or("header-lines", 1)?,
        at_match,
    };
    Ok(unit(TextMatchCheck::new(
        filter(body, ModifierTable::none())?,
        rule,
        body.required("message")?,
    )))
}
