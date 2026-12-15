//! The factories of the literals checks.

use crate::domain::checks::literals::backreference::UselessBackreferenceCheck;
use crate::domain::checks::literals::constant_binary::ConstantBinaryExpressionCheck;
use crate::domain::checks::literals::escapes::{StringEscapeCheck, UselessEscapeCheck};
use crate::domain::checks::literals::magic::{
    MagicNumber, MagicNumberCheck, MagicNumberFlags, parse_number,
};
use crate::domain::checks::literals::misleading::MisleadingCharacterClassCheck;
use crate::domain::checks::literals::precision::LossOfPrecisionCheck;
use crate::domain::checks::literals::regex::{InvalidRegexpCheck, PreferRegexLiteralsCheck};
use crate::domain::flags::Flags;
use crate::domain::checks::literals::whitespace::{IrregularWhitespaceCheck, Skips};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;

const MESSAGE: &str = "message";
const IGNORE_NUMBERS: &str = "ignore-numbers";

fn unit(check: impl RuleCheck + 'static) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(check)))
}

/// A factory of a check whose only parameter is its message.
fn message_only<C: RuleCheck + 'static>(build: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| unit(build(body.required(MESSAGE)?)))
}

fn useless_escape(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(UselessEscapeCheck::new(
        body.optional_strings("allow-regex-characters")?,
        body.required(MESSAGE)?,
    ))
}

fn invalid_regexp(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(InvalidRegexpCheck::new(
        body.optional_strings("allow-constructor-flags")?,
    ))
}

fn prefer_regex_literals(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(PreferRegexLiteralsCheck::new(
        body.boolean_or("disallow-redundant-wrapping", false)?,
        body.required(MESSAGE)?,
    ))
}

fn string_escape(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(StringEscapeCheck::new(
        body.boolean_or("decimal", false)?,
        body.required(MESSAGE)?,
    ))
}

fn irregular_whitespace(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let skips = Skips::new(Flags::read(
        &[
            ("skip-comments", Skips::COMMENTS, false),
            ("skip-jsx-text", Skips::JSX_TEXT, false),
            ("skip-reg-exps", Skips::REGEXPS, false),
            ("skip-strings", Skips::STRINGS, false),
            ("skip-templates", Skips::TEMPLATES, false),
        ],
        |key, default| body.boolean_or(key, default),
    )?);
    unit(IrregularWhitespaceCheck::new(
        skips,
        body.required(MESSAGE)?,
    ))
}

fn ignore_numbers(body: &RuleBody) -> Result<Vec<MagicNumber>, BodyError> {
    body.strings(IGNORE_NUMBERS)?
        .into_iter()
        .map(|entry| {
            parse_number(&entry).ok_or_else(|| {
                BodyError::Invalid(format!(
                    "'{IGNORE_NUMBERS}' entry '{entry}' is not a number"
                ))
            })
        })
        .collect()
}

fn magic_number(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let flags = Flags::read(
        &[
            ("detect-objects", MagicNumberFlags::DETECT_OBJECTS, false),
            ("ignore-array-indexes", MagicNumberFlags::IGNORE_ARRAY_INDEXES, false),
            ("ignore-default-values", MagicNumberFlags::IGNORE_DEFAULT_VALUES, false),
            (
                "ignore-class-field-initial-values",
                MagicNumberFlags::IGNORE_CLASS_FIELD_INITIAL_VALUES,
                false,
            ),
            ("enforce-const", MagicNumberFlags::ENFORCE_CONST, false),
        ],
        |key, default| body.boolean_or(key, default),
    )?;
    let flags = MagicNumberFlags::new(flags);
    unit(MagicNumberCheck::new(
        ignore_numbers(body)?,
        flags,
        body.required(MESSAGE)?,
        body.required("const-message")?,
    ))
}

fn constant_binary_expression(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(ConstantBinaryExpressionCheck::new(
        body.required("operand-message")?,
        body.required("short-circuit-message")?,
    ))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "node-no-useless-escape".to_owned(),
            CheckFactory::new(useless_escape),
        ),
        (
            "node-no-useless-backreference".to_owned(),
            message_only(UselessBackreferenceCheck::new),
        ),
        (
            "node-no-misleading-character-class".to_owned(),
            message_only(MisleadingCharacterClassCheck::new),
        ),
        (
            "node-no-loss-of-precision".to_owned(),
            message_only(LossOfPrecisionCheck::new),
        ),
        (
            "node-no-invalid-regexp".to_owned(),
            CheckFactory::new(invalid_regexp),
        ),
        (
            "node-prefer-regex-literals".to_owned(),
            CheckFactory::new(prefer_regex_literals),
        ),
        (
            "node-string-escape".to_owned(),
            CheckFactory::new(string_escape),
        ),
        (
            "node-no-irregular-whitespace".to_owned(),
            CheckFactory::new(irregular_whitespace),
        ),
        (
            "node-magic-number".to_owned(),
            CheckFactory::new(magic_number),
        ),
        (
            "node-no-constant-binary-expression".to_owned(),
            CheckFactory::new(constant_binary_expression),
        ),
    ])
}
