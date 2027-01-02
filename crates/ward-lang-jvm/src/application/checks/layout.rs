//! The factories of the layout checks.
use super::factories::{Plain, built, compile, find_check, message_only, optional, pattern_or, plain_table};
use crate::domain::checks::finder_checks::{Find, FindCheck};
use crate::domain::checks::layout::{
    array_commas, blocks, comment_style, curly, enum_commas, enum_semicolons, file_header, illegal_symbol,
    package_location, text_patterns,
};
use crate::domain::checks::layout::file_header::Line;
use crate::domain::checks::layout::illegal_symbol::Token;
use crate::domain::checks::layout::text_block::text_block_format;
use crate::domain::checks::layout::text_patterns::{Count, FileName, TextPattern};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 11] = [
    ("package-location", package_location::package_location),
    ("text-block-google-style-formatting", text_block_format),
    ("trailing-comment", comment_style::trailing_comment),
    ("almost-javadoc", comment_style::almost_javadoc),
    ("argument-trailing-comment", comment_style::argument_trailing_comment),
    ("newline-at-end-of-file", comment_style::newline_at_end_of_file),
    ("google-right-curly", curly::google_right_curly),
    ("self-recursive-method", curly::self_recursive_method),
    ("infinite-recursion", curly::infinite_recursion),
    ("variable-can-be-inlined", curly::variable_can_be_inlined),
    ("enum-semicolon-only", enum_semicolons::enum_semicolon_only),
];

const FINDS: [(&str, Find); 1] = [
    ("no-enum-trailing-comma", enum_commas::NO_ENUM_TRAILING_COMMA),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(FINDS
        .into_iter()
        .map(|(name, find)| (name.to_owned(), message_only(find))));
    all.extend(first_factories());
    all.extend(second_factories());
    all
}

fn first_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("file-header".to_owned(), CheckFactory::new(header)),
        ("file-regexp-header".to_owned(), CheckFactory::new(regexp_header)),
        ("file-multi-regexp-header".to_owned(), CheckFactory::new(multi_file_regexp_header)),
        ("illegal-symbol".to_owned(), CheckFactory::new(illegal_symbol)),
        ("file-regexp".to_owned(), CheckFactory::new(regexp)),
        ("file-regexp-multiline".to_owned(), CheckFactory::new(regexp_multiline)),
        ("file-regexp-singleline-java".to_owned(), CheckFactory::new(regexp_singleline_java)),
        ("file-name-regexp".to_owned(), CheckFactory::new(regexp_on_filename)),
        ("file-line-ending".to_owned(), CheckFactory::new(line_ending)),
        (
            "left-curly".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    curly::left_curly(body.boolean_or("ignore-enums", false)?),
                )
            }),
        ),
        (
            "right-curly".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let alone = match body.required("option")?.as_str() {
                    "alone" => true,
                    "same" => false,
                    other => {
                        return Err(BodyError::Invalid(format!(
                            "option must be same or alone, not {other}"
                        )));
                    }
                };
                built(body, curly::right_curly(alone))
            }),
        ),
        (
            "array-trailing-comma".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let demand = body.boolean_or("always-demand-trailing-comma", false)?;
                let check = FindCheck::new(
                    body.required("message")?,
                    array_commas::array_trailing_comma(demand),
                );
                Ok(BuiltCheck::Unit(Box::new(check)))
            }),
        ),
        (
            "need-braces".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    blocks::need_braces(body.boolean_or("allow-empty-loop-body", false)?),
                )
            }),
        ),
        (
            "avoid-nested-blocks".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    blocks::avoid_nested_blocks(body.boolean_or("allow-in-switch-case", false)?),
                )
            }),
        ),
        (
            "empty-block".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let text_allowed = match body.required("option")?.as_str() {
                    "text" => true,
                    "statement" => false,
                    other => {
                        return Err(BodyError::Invalid(format!(
                            "option must be statement or text, not {other}"
                        )));
                    }
                };
                built(body, blocks::empty_block(text_allowed))
            }),
        ),
    ])
}

fn second_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "uncommented-empty-body".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(body, blocks::uncommented_empty_body(body.required("owner")?))
            }),
        ),
        (
            "empty-catch-block".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let find = blocks::empty_catch(
                    pattern_or(body, "comment-format", ".*")?,
                    pattern_or(body, "exception-variable-name", "^$")?,
                );
                built(body, find)
            }),
        ),
        (
            "one-statement-per-line".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    blocks::one_statement_per_line(
                        body.boolean_or("treat-try-resources-as-statement", false)?,
                    ),
                )
            }),
        ),
    ])
}

fn header(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    find_check(body, file_header::file_header(headers(body, "header", false)?, ignored_lines(body)?))
}

fn headers(body: &RuleBody, key: &str, patterns: bool) -> Result<Vec<Vec<Line>>, BodyError> {
    let texts = if key == "headers" { body.string_list(key)? } else { vec![body.string_or(key, "")?] };
    texts
        .iter()
        .filter(|text| !text.is_empty())
        .map(|text| file_header::header_lines(text, patterns).map_err(|e| BodyError::Invalid(format!("{key}: {e}"))))
        .collect()
}

fn ignored_lines(body: &RuleBody) -> Result<Vec<usize>, BodyError> {
    body.string_or("ignore-lines", "")?
        .split(',')
        .filter(|n| !n.trim().is_empty())
        .map(|n| n.trim().parse().map_err(|_| BodyError::Invalid(format!("ignore-lines: {n}"))))
        .collect()
}

fn regexp_header(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    find_check(body, file_header::file_header(headers(body, "header", true)?, ignored_lines(body)?))
}

fn multi_file_regexp_header(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    find_check(body, file_header::file_header(headers(body, "headers", true)?, ignored_lines(body)?))
}

fn illegal_symbol(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let ranges = illegal_symbol::code_ranges(&body.required("symbol-codes")?)
        .map_err(|part| BodyError::Invalid(format!("symbol-codes: {part}")))?;
    let tokens = body
        .string_list("tokens")?
        .iter()
        .map(|name| Token::of(name).ok_or_else(|| BodyError::Invalid(format!("tokens: {name}"))))
        .collect::<Result<Vec<_>, _>>()?;
    find_check(body, illegal_symbol::illegal_symbol(ranges, tokens))
}

fn regexp(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let Some(config) = text_pattern(body, body.boolean_or("ignore-comments", false)?)? else { return nothing(body) };
    find_check(body, text_patterns::regexp_file(config, body.boolean_or("illegal-pattern", true)?))
}

/// The pattern of `format`, matched at line boundaries, or none when the rule has no format.
fn text_pattern(body: &RuleBody, ignore_comments: bool) -> Result<Option<TextPattern>, BodyError> {
    let format = body.string_or("format", "")?;
    if format.is_empty() {
        return Ok(None);
    }
    let flag = if body.boolean_or("ignore-case", false)? { "(?mi)" } else { "(?m)" };
    log::debug!("event=text_pattern_configured ignore_comments={ignore_comments}");
    Ok(Some(TextPattern { pattern: compile(&format!("{flag}{format}"), "format")?, written: format, ignore_comments }))
}

fn nothing(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    find_check(body, Box::new(|_, _| Vec::new()))
}

fn regexp_multiline(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    counted(body, !body.boolean_or("match-across-lines", false)?, false)
}

fn counted(body: &RuleBody, by_line: bool, ignore_comments: bool) -> Result<BuiltCheck, BodyError> {
    let Some(config) = text_pattern(body, ignore_comments)? else { return nothing(body) };
    let count = Count { by_line, minimum: body.integer_or("minimum", 0)?, maximum: body.integer_or("maximum", 0)? };
    find_check(body, text_patterns::pattern_count(config, count))
}

fn regexp_singleline_java(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    counted(body, true, body.boolean_or("ignore-comments", false)?)
}

fn regexp_on_filename(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let config = FileName {
        folder: optional(body, "folder-pattern")?,
        name: optional(body, "file-name-pattern")?,
        report_match: body.boolean_or("match", true)?,
        without_extension: body.boolean_or("ignore-file-name-extensions", false)?,
    };
    find_check(body, text_patterns::regexp_on_filename(config))
}

fn line_ending(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let expected = body.string_or("line-ending", "lf")?;
    if !matches!(expected.as_str(), "lf" | "crlf" | "cr") {
        return Err(BodyError::Invalid(format!("line-ending: {expected}")));
    }
    find_check(body, text_patterns::line_ending(&expected))
}
