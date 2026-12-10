//! Call arguments and the extra sites a call can carry.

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
        name: VECTOR.to_owned(),
        qualifier: String::new(),
        receiver_type: Some(SUBPROCESS.to_owned()),
        annotations: Vec::new(),
        arguments: vec![values[0].span],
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
        name: name.to_owned(),
        qualifier: qualifier.to_owned(),
        receiver_type: receiver,
        annotations: Vec::new(),
        arguments: spans,
        span: chain,
    }
}
