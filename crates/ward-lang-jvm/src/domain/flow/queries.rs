//! Strings built from a constant host and a query: concatenations and `format` calls.

use super::syntax::{parts, text};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode};
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) const NAME: &str = "<constant-host-query>";
const LITERAL: &str = r#"^"((?:[^"\\]|\\.)*+)"$"#;
const CONSTANT_BASE: &str = r"^https?://[^/?#\s\\@]+(?:[^?#\s]*)[?#]";

fn regex(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

static LITERAL_PATTERN: LazyLock<JavaRegex> = LazyLock::new(|| regex(LITERAL));
static CONSTANT_BASE_PATTERN: LazyLock<JavaRegex> = LazyLock::new(|| regex(CONSTANT_BASE));

fn literal_of(written: &str) -> Option<String> {
    LITERAL_PATTERN
        .captures(written)
        .map(|found| found.text(1).to_owned())
}

fn flatten<'a>(node: &'a SyntaxNode, operands: &mut Vec<&'a SyntaxNode>) {
    let inner = parts(node);
    if node.kind == "expression" && inner.len() == 3 && text(inner[1]) == "+" {
        flatten(inner[0], operands);
        operands.push(inner[2]);
    } else {
        operands.push(node);
    }
}

fn site(spans: Vec<Span>, span: Span) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Call,
        name: NAME.to_owned(),
        qualifier: String::new(),
        receiver_type: None,
        annotations: Vec::new(),
        arguments: spans,
        span,
    }
}

fn built(prefix: &str, values: &[&SyntaxNode], span: Span) -> Option<FlowSite> {
    if values.is_empty() || !CONSTANT_BASE_PATTERN.is_match(prefix) {
        return None;
    }
    Some(site(values.iter().map(|v| v.span).collect(), span))
}

/// A `+` chain that starts with a constant URL and a query, then adds values.
pub(super) fn concatenation(node: &SyntaxNode) -> Option<FlowSite> {
    let mut operands = Vec::new();
    flatten(node, &mut operands);
    let mut prefix = String::new();
    let mut next = 0;
    while next < operands.len() {
        let Some(literal) = literal_of(&text(operands[next])) else {
            break;
        };
        prefix.push_str(&literal);
        next += 1;
    }
    built(&prefix, &operands[next..], node.span)
}

fn until_format(pattern: &str) -> &str {
    pattern
        .find('%')
        .map_or(pattern, |percent| &pattern[..percent])
}

/// `String.format("https://h/?q=%s", v)` and `"https://h/?q=%s".formatted(v)`.
pub(super) fn format(
    name: &str,
    qualifier: &str,
    arguments: &[&SyntaxNode],
    span: Span,
) -> Option<FlowSite> {
    if name == "format"
        && (qualifier == "String" || qualifier == "java.lang.String")
        && !arguments.is_empty()
    {
        let pattern = literal_of(&text(arguments[0]))?;
        return built(until_format(&pattern), &arguments[1..], span);
    }
    if name == "formatted" && qualifier.starts_with('"') {
        let pattern = literal_of(qualifier)?;
        return built(until_format(&pattern), arguments, span);
    }
    None
}
