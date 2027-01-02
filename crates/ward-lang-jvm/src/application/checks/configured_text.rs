//! The factories of the checks that read a pattern, a file name pattern, a line ending, a tag or a
//! set of node kinds from the rule body. A check with nothing configured reports nothing.
use crate::domain::checks::collections::covariant_store;
use crate::domain::checks::shapes::descendant_token::{self, Limits};
use crate::domain::checks::control_flow::loop_calls;
use crate::domain::checks::inheritance::override_checks;
use crate::domain::checks::fields::require_this;
use crate::domain::checks::javadoc::javadoc_inline;
use crate::domain::checks::javadoc::package_docs::{self, PackageInfoCheck};
use crate::domain::checks::finder_checks::{FindBoxed, FindCheck, TypedCheck};
use crate::domain::checks::layout::text_patterns::{self, Count, FileName, TextPattern};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

const DEFAULT_TAG_KINDS: [&str; 5] =
    ["classDeclaration", "interfaceDeclaration", "enumDeclaration", "recordDeclaration", "annotationTypeDeclaration"];

fn compile(source: &str, key: &str) -> Result<JavaRegex, BodyError> {
    JavaRegex::new(source).map_err(|e| BodyError::Invalid(format!("{key}: {}", e.reason())))
}

fn optional(body: &RuleBody, key: &str) -> Result<Option<JavaRegex>, BodyError> {
    let source = body.string_or(key, "")?;
    if source.is_empty() { Ok(None) } else { compile(&source, key).map(Some) }
}

fn built(body: &RuleBody, find: FindBoxed) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(body.required("message")?, find))))
}

fn nothing(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(body, Box::new(|_, _| Vec::new()))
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

fn regexp(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let Some(config) = text_pattern(body, body.boolean_or("ignore-comments", false)?)? else { return nothing(body) };
    built(body, text_patterns::regexp_file(config, body.boolean_or("illegal-pattern", true)?))
}

fn counted(body: &RuleBody, by_line: bool, ignore_comments: bool) -> Result<BuiltCheck, BodyError> {
    let Some(config) = text_pattern(body, ignore_comments)? else { return nothing(body) };
    let count = Count { by_line, minimum: body.integer_or("minimum", 0)?, maximum: body.integer_or("maximum", 0)? };
    built(body, text_patterns::pattern_count(config, count))
}

fn regexp_multiline(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    counted(body, !body.boolean_or("match-across-lines", false)?, false)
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
    built(body, text_patterns::regexp_on_filename(config))
}

fn line_ending(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let expected = body.string_or("line-ending", "lf")?;
    if !matches!(expected.as_str(), "lf" | "crlf" | "cr") {
        return Err(BodyError::Invalid(format!("line-ending: {expected}")));
    }
    built(body, text_patterns::line_ending(&expected))
}

fn write_tag(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let kinds = if body.contains("kinds") { body.string_list("kinds")? } else { DEFAULT_TAG_KINDS.map(str::to_owned).to_vec() };
    built(body, javadoc_inline::write_tag(body.string_or("tag", "")?, optional(body, "tag-format")?, kinds))
}

fn descendant(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let limits = Limits {
        parents: body.string_list("parents")?,
        limited: body.string_list("limited")?,
        minimum_depth: body.integer_or("minimum-depth", 0)?,
        maximum_depth: body.integer_or("maximum-depth", usize::MAX)?,
        minimum_number: body.integer_or("minimum-number", 0)?,
        maximum_number: body.integer_or("maximum-number", usize::MAX)?,
        sum: body.boolean_or("sum-token-counts", false)?,
    };
    built(body, descendant_token::descendant_token(limits))
}

fn typed(body: &RuleBody, need: ward_analysis_engine::domain::rule::FactNeed, find: crate::domain::checks::finder_checks::TypedFind) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(body.required("message")?, need, find))))
}

fn package_info_file(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Project(Box::new(PackageInfoCheck { message: body.required("message")? })))
}

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("file-regexp".to_owned(), CheckFactory::new(regexp)),
        ("file-regexp-multiline".to_owned(), CheckFactory::new(regexp_multiline)),
        ("file-regexp-singleline-java".to_owned(), CheckFactory::new(regexp_singleline_java)),
        ("file-name-regexp".to_owned(), CheckFactory::new(regexp_on_filename)),
        ("file-line-ending".to_owned(), CheckFactory::new(line_ending)),
        ("javadoc-write-tag".to_owned(), CheckFactory::new(write_tag)),
        ("descendant-token".to_owned(), CheckFactory::new(descendant)),
        ("package-info-file".to_owned(), CheckFactory::new(package_info_file)),
        ("javadoc-package-comment".to_owned(), CheckFactory::new(|body| built(body, package_docs::missing_javadoc_package()))),
        ("javadoc-prefer-code-or-snippet".to_owned(), CheckFactory::new(|body| built(body, javadoc_inline::prefer_code_or_snippet()))),
        ("covariant-array-store".to_owned(), CheckFactory::new(|body| built(body, covariant_store::covariant_store()))),
        ("pattern-compile-in-loop-indirect".to_owned(), CheckFactory::new(|body| built(body, loop_calls::pattern_compile_in_loop_indirect()))),
        ("require-this".to_owned(), CheckFactory::new(|body| built(body, require_this::require_this()))),
        ("widened-override".to_owned(), CheckFactory::new(|body| typed(body, override_checks::widened_need(), override_checks::widened_override()))),
        ("useless-abstract-method".to_owned(), CheckFactory::new(|body| typed(body, override_checks::useless_need(), override_checks::useless_abstract()))),
        ("javadoc-prefer-literal".to_owned(), CheckFactory::new(|body| built(body, javadoc_inline::prefer_literal()))),
    ])
}
