//! The factories of the checks that read a configured tag, pattern, header or symbol set.
use crate::domain::checks::layout::file_header::{self, Line};
use crate::domain::checks::layout::illegal_symbol::{self, Token};
use crate::domain::checks::javadoc::javadoc_configured::{self as configured, TypeDoc};
use crate::domain::checks::finder_checks::{FindBoxed, FindCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

fn pattern(body: &RuleBody, key: &str) -> Result<Option<JavaRegex>, BodyError> {
    let source = body.string_or(key, "")?;
    if source.is_empty() {
        return Ok(None);
    }
    JavaRegex::new(&source).map(Some).map_err(|e| BodyError::Invalid(format!("{key}: {}", e.reason())))
}

fn built(body: &RuleBody, find: FindBoxed) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(body.required("message")?, find))))
}

fn illegal_block_tag(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let tag = body.string_or("tag", "")?;
    let wanted = pattern(body, "tag-text-pattern")?
        .map_or_else(|| JavaRegex::new("^$").map_err(|e| BodyError::Invalid(e.reason().to_owned())), Ok)?;
    log::debug!("event=illegal_block_tag_configured tag_set={}", !tag.is_empty());
    built(body, configured::illegal_block_tag(&tag, wanted))
}

fn javadoc_regexp(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let format = body.string_or("format", "")?;
    if format.is_empty() {
        return built(body, Box::new(|_, _| Vec::new()));
    }
    let flag = if body.boolean_or("ignore-case", false)? { "(?i)" } else { "" };
    let compiled = JavaRegex::new(&format!("{flag}{format}")).map_err(|e| BodyError::Invalid(format!("format: {}", e.reason())))?;
    built(body, configured::javadoc_regexp(compiled, body.boolean_or("ignore-markup", false)?))
}

fn link_well_known_api(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = configured::link_well_known_api(
        body.string_list("well-known-qualified-packages")?,
        body.string_list("well-known-simple-names")?,
    );
    built(body, find)
}

fn javadoc_type(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let config = TypeDoc {
        allow_missing_param_tags: body.boolean_or("allow-missing-param-tags", false)?,
        allowed_annotations: body.string_list("allowed-annotations")?,
        author: pattern(body, "author-format")?,
        version: pattern(body, "version-format")?,
    };
    built(body, configured::javadoc_type(config))
}

fn ignored_lines(body: &RuleBody) -> Result<Vec<usize>, BodyError> {
    body.string_or("ignore-lines", "")?
        .split(',')
        .filter(|n| !n.trim().is_empty())
        .map(|n| n.trim().parse().map_err(|_| BodyError::Invalid(format!("ignore-lines: {n}"))))
        .collect()
}

fn headers(body: &RuleBody, key: &str, patterns: bool) -> Result<Vec<Vec<Line>>, BodyError> {
    let texts = if key == "headers" { body.string_list(key)? } else { vec![body.string_or(key, "")?] };
    texts
        .iter()
        .filter(|text| !text.is_empty())
        .map(|text| file_header::header_lines(text, patterns).map_err(|e| BodyError::Invalid(format!("{key}: {e}"))))
        .collect()
}

fn header(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(body, file_header::file_header(headers(body, "header", false)?, ignored_lines(body)?))
}

fn regexp_header(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(body, file_header::file_header(headers(body, "header", true)?, ignored_lines(body)?))
}

fn multi_file_regexp_header(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(body, file_header::file_header(headers(body, "headers", true)?, ignored_lines(body)?))
}

fn illegal_symbol(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let ranges = illegal_symbol::code_ranges(&body.required("symbol-codes")?)
        .map_err(|part| BodyError::Invalid(format!("symbol-codes: {part}")))?;
    let tokens = body
        .string_list("tokens")?
        .iter()
        .map(|name| Token::of(name).ok_or_else(|| BodyError::Invalid(format!("tokens: {name}"))))
        .collect::<Result<Vec<_>, _>>()?;
    built(body, illegal_symbol::illegal_symbol(ranges, tokens))
}

fn plain(name: &str, find: fn() -> FindBoxed) -> (String, CheckFactory) {
    let build = move |body: &RuleBody| built(body, find());
    (name.to_owned(), CheckFactory::new(build))
}

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("illegal-block-tag".to_owned(), CheckFactory::new(illegal_block_tag)),
        ("javadoc-regexp".to_owned(), CheckFactory::new(javadoc_regexp)),
        ("javadoc-link-well-known-api".to_owned(), CheckFactory::new(link_well_known_api)),
        ("javadoc-type".to_owned(), CheckFactory::new(javadoc_type)),
        ("file-header".to_owned(), CheckFactory::new(header)),
        ("file-regexp-header".to_owned(), CheckFactory::new(regexp_header)),
        ("file-multi-regexp-header".to_owned(), CheckFactory::new(multi_file_regexp_header)),
        ("illegal-symbol".to_owned(), CheckFactory::new(illegal_symbol)),
        plain("javadoc-no-error-in-throws-tag", configured::no_error_in_throws),
        plain("javadoc-end-comment-delimiter", configured::end_comment_delimiter),
        plain("javadoc-throws-order", configured::throws_order),
        plain("javadoc-see-tag-order", configured::see_tag_order),
        plain("javadoc-link-first-occurrence", configured::link_first_occurrence),
    ])
}
