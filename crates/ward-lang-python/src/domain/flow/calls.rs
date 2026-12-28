//! Call arguments and the extra sites a call can carry.

use crate::domain::syntax::TRIPLE_QUOTE_LEN;
use super::super::syntax::{
    THREE_PARTS, children, first_of_kind, first_text, index_of_token, is_token, text, tokens,
};
use super::tokens::empty_at_start;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode};

const VECTOR: &str = "argument-vector";
const SUBPROCESS: &str = "subprocess";

/// The value of each argument of a call trailer.
pub fn values(trailer: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for list in children(trailer, "arglist") {
        for argument in children(list, "argument") {
            if let Some(value) = value_of(argument) {
                found.push(value);
            }
        }
    }
    found
}

fn value_of(argument: &SyntaxNode) -> Option<&SyntaxNode> {
    let parts = &argument.children;
    let prefixed = parts.len() > 1 && parts[0].children.is_empty();
    let keyword = parts.len() > 1 && is_token(&parts[1], "=");
    if prefixed || keyword {
        parts.last()
    } else {
        parts.first()
    }
}

/// Whether the call passes `name=value` as a keyword with a one-token value.
pub fn passes(trailer: &SyntaxNode, name: &str, value: &str) -> bool {
    children(trailer, "arglist")
        .into_iter()
        .flat_map(|list| children(list, "argument"))
        .any(|argument| is_keyword(&argument.children, name, value))
}

fn is_keyword(parts: &[SyntaxNode], name: &str, value: &str) -> bool {
    parts.len() == THREE_PARTS
        && first_text(&parts[0]) == name
        && is_token(&parts[1], "=")
        && tokens(&parts[2]).len() == 1
        && first_text(&parts[2]) == value
}

fn is_sequence_display(value: &SyntaxNode) -> bool {
    let all = tokens(value);
    let first = first_text(value);
    let last = all.last().map_or("", |token| text(token));
    (first == "[" && last == "]") || is_tuple(value, &first, last)
}

fn is_tuple(value: &SyntaxNode, first: &str, last: &str) -> bool {
    first == "("
        && last == ")"
        && first_of_kind(value, "testlist_comp")
            .is_some_and(|items| index_of_token(&items.children, ",").is_some())
}

/// Whether the trailer opens with `token`.
pub fn opens(trailer: &SyntaxNode, token: &str) -> bool {
    trailer
        .children
        .first()
        .is_some_and(|first| is_token(first, token))
}

fn is_vector(module: &str, values: &[&SyntaxNode], trailer: &SyntaxNode) -> bool {
    module == SUBPROCESS
        && values
            .first()
            .is_some_and(|first| is_sequence_display(first))
            && !passes(trailer, "shell", "True")
}

/// The spans of the arguments; a subprocess vector is an empty span at its start.
pub fn spans(module: &str, values: &[&SyntaxNode], trailer: &SyntaxNode) -> Vec<Span> {
    let mut spans: Vec<Span> = values.iter().map(|value| value.span).collect();
    if is_vector(module, values, trailer) {
        spans[0] = empty_at_start(spans[0]);
    }
    spans
}

/// A call site and, for a subprocess argument vector, the site of the vector.
pub fn with_vector(call: FlowSite, values: &[&SyntaxNode], trailer: &SyntaxNode) -> Vec<FlowSite> {
    let module = call.receiver_type.clone().unwrap_or_default();
    if !is_vector(&module, values, trailer) {
        return vec![call];
    }
    let vector = FlowSite {
        kind: FlowSiteKind::Call,
        name: VECTOR.into(),
        qualifier: Default::default(),
        receiver_type: Some(SUBPROCESS.into()),
        annotations: Default::default(),
        arguments: vec![values[0].span].into(),
        span: call.span,
    };
    vec![call, vector]
}

/// A plain call site.
pub fn call_site(
    name: &str,
    qualifier: &str,
    receiver: Option<String>,
    chain: Span,
    spans: Vec<Span>,
) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Call,
        name: name.into(),
        qualifier: qualifier.into(),
        receiver_type: receiver.map(Into::into),
        annotations: Default::default(),
        arguments: spans.into(),
        span: chain,
    }
}

/// The spans of the arguments that a `%r` or `%a` placeholder of the format string (the first
/// of `values`, a plain literal) prints as their representation, which escapes line breaks.
pub fn represented(values: &[&SyntaxNode]) -> Vec<Span> {
    let Some((format, rest)) = values.split_first() else {
        return Vec::new();
    };
    placeholders(format, rest.iter().map(|value| value.span))
}

/// The spans of `"...%r..." % value` or `% (a, b)` that a `%r` or `%a` placeholder prints.
pub fn represented_operands(node: &SyntaxNode) -> Vec<Span> {
    let [format, operator, operand] = node.children.as_slice() else {
        return Vec::new();
    };
    if !matches!(node.kind.as_str(), "expr" | "term") || text(operator) != "%" {
        return Vec::new();
    }
    let listed = match operand.children.as_slice() {
        [open, list, _] if operand.kind == "atom" && text(open) == "(" && list.kind == "testlist_comp" => {
            list.children.iter().filter(|item| text(item) != ",").map(|item| item.span).collect()
        }
        _ => vec![operand.span],
    };
    placeholders(format, listed.into_iter())
}

fn placeholders(format: &SyntaxNode, values: impl Iterator<Item = Span>) -> Vec<Span> {
    let all = tokens(format);
    let [token] = all.as_slice() else {
        return Vec::new();
    };
    let Some(body) = literal_body(text(token)) else {
        return Vec::new();
    };
    conversions(body)
        .into_iter()
        .zip(values)
        .filter(|(conversion, _)| matches!(conversion, 'r' | 'a'))
        .map(|(_, value)| value)
        .collect()
}

/// The text between the quotes of a string token that has no `f` or `b` prefix.
fn literal_body(token: &str) -> Option<&str> {
    let quote = token.find(['"', '\''])?;
    if !token[..quote].chars().all(|c| matches!(c, 'r' | 'R' | 'u' | 'U')) {
        return None;
    }
    let literal = &token[quote..];
    let width = if literal.starts_with("\"\"\"") || literal.starts_with("'''") { TRIPLE_QUOTE_LEN } else { 1 };
    literal.get(width..literal.len().checked_sub(width)?)
}

/// The conversion letter of each `%` placeholder in order, or none when the string names its
/// fields (`%(name)s`) or takes a width from an argument (`%*d`).
fn conversions(body: &str) -> Vec<char> {
    let mut found = Vec::new();
    let mut chars = body.chars().peekable();
    while let Some(current) = chars.next() {
        if current != '%' {
            continue;
        }
        while chars.peek().is_some_and(|c| matches!(c, '-' | '#' | '0'..='9' | ' ' | '+' | '.')) {
            chars.next();
        }
        match chars.next() {
            Some('%') | None => {}
            Some('(' | '*') => return Vec::new(),
            Some(conversion) => found.push(conversion),
        }
    }
    found
}
