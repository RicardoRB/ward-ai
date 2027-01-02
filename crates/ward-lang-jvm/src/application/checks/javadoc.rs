//! The factories of the javadoc checks.
use super::factories::{Plain, built, find_check, optional, plain_table, unmarked};
use crate::domain::checks::javadoc::{
    comment_tags, inherit_doc, javadoc_inline, javadoc_layout, javadoc_prose as prose, javadoc_tags as tags,
    package_docs,
};
use crate::domain::checks::javadoc::javadoc_configured::{TypeDoc, self as configured};
use crate::domain::checks::javadoc::package_docs::PackageInfoCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

const DEFAULT_TAG_KINDS: [&str; 5] =
    ["classDeclaration", "interfaceDeclaration", "enumDeclaration", "recordDeclaration", "annotationTypeDeclaration"];

const PLAIN: [Plain; 25] = [
    ("javadoc-tags-on-field", tags::tags_on_field),
    ("javadoc-tags-on-type", tags::tags_on_type),
    ("javadoc-tags-on-package", tags::tags_on_package),
    ("javadoc-param-order", tags::param_order),
    ("javadoc-unrecognised-tag", tags::unrecognised_tag),
    ("javadoc-exception-tag", tags::exception_tag),
    ("javadoc-url-in-see", tags::url_in_see),
    ("javadoc-block-tag-location", tags::block_tag_location),
    ("javadoc-malformed-inline-tag", tags::malformed_inline_tag),
    ("javadoc-escaped-entity", tags::escaped_entity),
    ("javadoc-unescaped-entity", prose::unescaped_entity),
    ("javadoc-invalid-throws", prose::invalid_throws),
    ("invalid-param", comment_tags::invalid_param),
    ("inherit-doc", inherit_doc::inherit_doc),
    ("single-line-javadoc", javadoc_layout::single_line_javadoc),
    ("javadoc-content-location", javadoc_layout::javadoc_content_location),
    ("require-empty-line-before-block-tag-group", javadoc_layout::require_empty_line_before_block_tag_group),
    ("javadoc-leading-asterisk-align", javadoc_layout::javadoc_leading_asterisk_align),
    ("javadoc-missing-leading-asterisk", javadoc_layout::javadoc_missing_leading_asterisk),
    ("javadoc-missing-whitespace-after-asterisk", javadoc_layout::javadoc_missing_whitespace_after_asterisk),
    (
        "multiline-comment-leading-asterisk-presence",
        javadoc_layout::multiline_comment_leading_asterisk_presence,
    ),
    ("javadoc-method", comment_tags::javadoc_method),
    ("summary-javadoc", comment_tags::summary_javadoc),
    ("invalid-inline-tag", comment_tags::invalid_inline_tag),
    ("invalid-javadoc-position", comment_tags::invalid_javadoc_position),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("illegal-block-tag".to_owned(), CheckFactory::new(illegal_block_tag)),
        ("javadoc-regexp".to_owned(), CheckFactory::new(javadoc_regexp)),
        ("javadoc-link-well-known-api".to_owned(), CheckFactory::new(link_well_known_api)),
        ("javadoc-type".to_owned(), CheckFactory::new(javadoc_type)),
        ("javadoc-no-error-in-throws-tag".to_owned(), unmarked(configured::no_error_in_throws)),
        ("javadoc-end-comment-delimiter".to_owned(), unmarked(configured::end_comment_delimiter)),
        ("javadoc-throws-order".to_owned(), unmarked(configured::throws_order)),
        ("javadoc-see-tag-order".to_owned(), unmarked(configured::see_tag_order)),
        ("javadoc-link-first-occurrence".to_owned(), unmarked(configured::link_first_occurrence)),
        ("javadoc-write-tag".to_owned(), CheckFactory::new(write_tag)),
        ("package-info-file".to_owned(), CheckFactory::new(package_info_file)),
        (
            "javadoc-package-comment".to_owned(),
            CheckFactory::new(|body| find_check(body, package_docs::missing_javadoc_package())),
        ),
        (
            "javadoc-prefer-code-or-snippet".to_owned(),
            CheckFactory::new(|body| find_check(body, javadoc_inline::prefer_code_or_snippet())),
        ),
        (
            "javadoc-prefer-literal".to_owned(),
            CheckFactory::new(|body| find_check(body, javadoc_inline::prefer_literal())),
        ),
        (
            "javadoc-tag-continuation-indentation".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    comment_tags::tag_continuation_indentation(body.integer("offset")?),
                )
            }),
        ),
        (
            "non-empty-atclause-description".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    comment_tags::non_empty_atclause_description(
                        body.strings("javadoc-tokens")?.into_iter().collect(),
                    ),
                )
            }),
        ),
        (
            "atclause-order".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let kinds = body
                    .optional_strings("target")?
                    .into_iter()
                    .map(|token| javadoc_kind(&token))
                    .collect();
                let modifiers = body.strings("modifiers")?.into_iter().collect();
                built(
                    body,
                    comment_tags::atclause_order(
                        kinds,
                        modifiers,
                        // The list is an order, so it is read as written, not sorted.
                        if body.contains("tag-order") { body.string_list("tag-order")? } else { Vec::new() },
                    ),
                )
            }),
        ),
        (
            "javadoc-paragraph".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    javadoc_layout::javadoc_paragraph(body.boolean_or("markdown", false)?),
                )
            }),
        ),
    ])
}

fn illegal_block_tag(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let tag = body.string_or("tag", "")?;
    let wanted = set_pattern(body, "tag-text-pattern")?
        .map_or_else(|| JavaRegex::new("^$").map_err(|e| BodyError::Invalid(e.reason().to_owned())), Ok)?;
    log::debug!("event=illegal_block_tag_configured tag_set={}", !tag.is_empty());
    find_check(body, configured::illegal_block_tag(&tag, wanted))
}

fn set_pattern(body: &RuleBody, key: &str) -> Result<Option<JavaRegex>, BodyError> {
    let source = body.string_or(key, "")?;
    if source.is_empty() {
        return Ok(None);
    }
    JavaRegex::new(&source).map(Some).map_err(|e| BodyError::Invalid(format!("{key}: {}", e.reason())))
}

fn javadoc_regexp(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let format = body.string_or("format", "")?;
    if format.is_empty() {
        return find_check(body, Box::new(|_, _| Vec::new()));
    }
    let flag = if body.boolean_or("ignore-case", false)? { "(?i)" } else { "" };
    let compiled = JavaRegex::new(&format!("{flag}{format}")).map_err(|e| BodyError::Invalid(format!("format: {}", e.reason())))?;
    find_check(body, configured::javadoc_regexp(compiled, body.boolean_or("ignore-markup", false)?))
}

fn link_well_known_api(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = configured::link_well_known_api(
        body.string_list("well-known-qualified-packages")?,
        body.string_list("well-known-simple-names")?,
    );
    find_check(body, find)
}

fn javadoc_type(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let config = TypeDoc {
        allow_missing_param_tags: body.boolean_or("allow-missing-param-tags", false)?,
        allowed_annotations: body.string_list("allowed-annotations")?,
        author: set_pattern(body, "author-format")?,
        version: set_pattern(body, "version-format")?,
    };
    find_check(body, configured::javadoc_type(config))
}

fn write_tag(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let kinds = if body.contains("kinds") { body.string_list("kinds")? } else { DEFAULT_TAG_KINDS.map(str::to_owned).to_vec() };
    find_check(body, javadoc_inline::write_tag(body.string_or("tag", "")?, optional(body, "tag-format")?, kinds))
}

fn package_info_file(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Project(Box::new(PackageInfoCheck { message: body.required("message")? })))
}

fn javadoc_kind(token: &str) -> String {
    match token {
        "CLASS_DEF" => "classDeclaration",
        "INTERFACE_DEF" => "interfaceDeclaration",
        "ENUM_DEF" => "enumDeclaration",
        "RECORD_DEF" => "recordDeclaration",
        "METHOD_DEF" => "methodDeclaration",
        "CTOR_DEF" => "constructorDeclaration",
        "COMPACT_CTOR_DEF" => "compactConstructorDeclaration",
        "VARIABLE_DEF" => "fieldDeclaration",
        other => other,
    }
    .to_owned()
}
