//! Strings built from a constant host and a query: concatenations and `format` calls.

use super::syntax::{parts, text};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode};
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) const NAME: &str = "<constant-host-query>";
/// The site of the values that follow a literal with a `?` or `#` in a built address, whatever
/// comes before it: the values only fill the query or the fragment, so they cannot change the host.
pub(super) const VALUES_NAME: &str = "<url-query-values>";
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

fn site(name: &str, spans: Vec<Span>, span: Span) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Call,
        name: name.to_owned(),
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
    Some(site(NAME, values.iter().map(|v| v.span).collect(), span))
}

/// The values after the first literal that holds a `?` or `#`: the operands that are not literals.
fn after_query<'a>(operands: &[&'a SyntaxNode]) -> Vec<&'a SyntaxNode> {
    let query = operands
        .iter()
        .position(|operand| literal_of(&text(operand)).is_some_and(|literal| literal.contains(['?', '#'])));
    query.map_or_else(Vec::new, |at| {
        operands[at + 1..].iter().copied().filter(|operand| literal_of(&text(operand)).is_none()).collect()
    })
}

fn query_values(values: &[&SyntaxNode], span: Span) -> Option<FlowSite> {
    (!values.is_empty()).then(|| site(VALUES_NAME, values.iter().map(|v| v.span).collect(), span))
}

/// A `+` chain that starts with a constant URL and a query, then adds values.
pub(super) fn concatenation(node: &SyntaxNode) -> Vec<FlowSite> {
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
    let values = after_query(&operands);
    built(&prefix, &operands[next..], node.span).into_iter().chain(query_values(&values, node.span)).collect()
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
) -> Vec<FlowSite> {
    let formatted = name == "format"
        && (qualifier == "String" || qualifier == "java.lang.String")
        && !arguments.is_empty();
    if formatted {
        return pattern_values(literal_of(&text(arguments[0])), &arguments[1..], span);
    }
    if name == "formatted" && qualifier.starts_with('"') {
        return pattern_values(literal_of(qualifier), arguments, span);
    }
    Vec::new()
}

/// The sites of the values of a format whose pattern is `pattern`: a constant address, or any
/// pattern whose text before the first `%` holds a `?` or `#`.
fn pattern_values(pattern: Option<String>, values: &[&SyntaxNode], span: Span) -> Vec<FlowSite> {
    let Some(pattern) = pattern else { return Vec::new() };
    let head = until_format(&pattern);
    let query = head.contains(['?', '#']).then(|| query_values(values, span)).flatten();
    built(head, values, span).into_iter().chain(query).collect()
}
