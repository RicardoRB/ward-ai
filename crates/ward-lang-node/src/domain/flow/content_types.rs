//! The calls that set the content type of a response, or its `X-Content-Type-Options`, as
//! `NodeContentTypes` finds them. Each gives sites of kind content type named `json`, `plain`,
//! `nosniff` or `other`, with the response as written for qualifier.

use super::shapes::plain_site;
use crate::domain::syntax::text;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, SyntaxNode};
use ward_analysis_engine::domain::regex::JavaRegex;

fn pattern(text: &str) -> JavaRegex {
    JavaRegex::new(text).expect("a content type pattern")
}

static JSON_TYPE: LazyLock<JavaRegex> = LazyLock::new(|| {
    pattern("^['\"`](?:json|application/(?:[\\w.+-]+\\+)?json)(?:;[^'\"`]*)?['\"`]$")
});
static PLAIN_TYPE: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("^['\"`]text/plain(?:;[^'\"`]*)?['\"`]$"));
static PLAIN_SHORT: LazyLock<JavaRegex> = LazyLock::new(|| pattern("^['\"`](?:text|txt)['\"`]$"));
static TYPE_HEADER: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("(?i)^['\"`]content-type['\"`]$"));
static OPTIONS_HEADER: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("(?i)^['\"`]x-content-type-options['\"`]$"));
static NOSNIFF_VALUE: LazyLock<JavaRegex> = LazyLock::new(|| pattern("(?i)^['\"`]nosniff['\"`]$"));
static TYPE_FIELD: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("(?i)['\"`]?content-type['\"`]?:([^,}]*)"));
static OPTIONS_FIELD: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("(?i)['\"`]?x-content-type-options['\"`]?:['\"`]nosniff['\"`]"));

const JSON: &str = "json";
const PLAIN: &str = "plain";
const NOSNIFF: &str = "nosniff";
const OTHER: &str = "other";

/// The sites that a member call makes when it sets a content type or its options.
pub(super) fn content_types(
    callee: &SyntaxNode,
    inner: &[&SyntaxNode],
    values: &[&SyntaxNode],
) -> Vec<FlowSite> {
    let name = text(inner[inner.len() - 1]);
    let arguments: Vec<String> = values
        .iter()
        .map(|value| text(value).to_lowercase())
        .collect();
    let qualifier = text(inner[0]);
    kinds(&name, &arguments)
        .into_iter()
        .map(|kind| {
            plain_site(
                FlowSiteKind::ContentType,
                kind,
                qualifier.clone(),
                Vec::new(),
                callee.span,
            )
        })
        .collect()
}

fn kinds(name: &str, arguments: &[String]) -> Vec<&'static str> {
    if matches!(name, "setHeader" | "header" | "set" | "append") && arguments.len() == 2 {
        return header(&arguments[0], &arguments[1]);
    }
    if matches!(name, "type" | "contentType") && arguments.len() == 1 {
        return vec![type_kind(&arguments[0], true)];
    }
    if name == "removeHeader" && arguments.len() == 1 {
        let header = &arguments[0];
        return if TYPE_HEADER.is_match(header) || OPTIONS_HEADER.is_match(header) {
            vec![OTHER]
        } else {
            Vec::new()
        };
    }
    if name == "writeHead" && arguments.len() > 1 {
        return head(&arguments[1..]);
    }
    Vec::new()
}

fn header(header: &str, value: &str) -> Vec<&'static str> {
    if TYPE_HEADER.is_match(header) {
        return vec![type_kind(value, false)];
    }
    if OPTIONS_HEADER.is_match(header) && NOSNIFF_VALUE.is_match(value) {
        vec![NOSNIFF]
    } else {
        Vec::new()
    }
}

fn head(arguments: &[String]) -> Vec<&'static str> {
    let mut found = Vec::new();
    for argument in arguments {
        if let Some(field) = TYPE_FIELD.captures(argument) {
            found.push(type_kind(field.text(1), false));
        }
        if OPTIONS_FIELD.is_match(argument) {
            found.push(NOSNIFF);
        }
    }
    found
}

fn type_kind(value: &str, short_names: bool) -> &'static str {
    if JSON_TYPE.is_match(value) {
        return JSON;
    }
    if PLAIN_TYPE.is_match(value) || short_names && PLAIN_SHORT.is_match(value) {
        PLAIN
    } else {
        OTHER
    }
}
