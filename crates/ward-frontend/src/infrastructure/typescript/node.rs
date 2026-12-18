//! The rebuilt tree of a TypeScript or JavaScript unit: rule nodes, tokens, comments and empty
//! rules, and how they become the `SyntaxNode` of the analysis API.

use crate::infrastructure::source::{Src, Tok, span_between, token_span};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// A comment on the hidden channel.
pub(super) struct Comment {
    /// Code-point index of its first character.
    pub(super) start: i64,
    pub(super) span: Span,
    pub(super) text: String,
}

pub(super) enum J {
    R(&'static str, Vec<J>),
    T(Tok),
    C(Comment),
    /// A rule that matched nothing, with the token after it (ANTLR's start token).
    E(&'static str, Tok),
}

/// A rule node; a child built as `__splice` gives its children to the new node instead.
/// It counts itself and the tokens it holds against the budget of `src`; once that is spent the
/// node is empty and drops its children, so a measuring parse frees what it built.
pub(super) fn r(src: &Src, kind: &'static str, children: Vec<J>) -> J {
    let mut out = Vec::with_capacity(children.len());
    for child in children {
        match child {
            J::R(SPLICE, inner) => out.extend(inner),
            other => out.push(other),
        }
    }
    let held = out.iter().filter(|c| matches!(c, J::T(_) | J::E(..))).count() as u64;
    if kind != SPLICE && !src.budget.spend(1 + held) {
        return J::R(kind, Vec::new());
    }
    J::R(kind, out)
}

/// The kind of a group of nodes that `r` puts into its parent.
pub(super) const SPLICE: &str = "__splice";

fn first_index(node: &J) -> Option<i64> {
    match node {
        J::T(t) | J::E(_, t) => Some(t.start),
        J::C(_) => None,
        J::R(_, children) => children.iter().find_map(first_index),
    }
}

/// Puts each comment before the outermost node that starts at the token after it, as
/// `SyntaxTreeMapper.commentsBefore` does.
pub(super) fn place(
    node: J,
    comments: &mut std::vec::IntoIter<Comment>,
    pending: &mut Option<Comment>,
) -> J {
    let J::R(kind, children) = node else {
        return node;
    };
    let mut out = Vec::with_capacity(children.len());
    for child in children {
        if let Some(first) = first_index(&child) {
            drain_before(first, comments, pending, &mut out);
        }
        out.push(place(child, comments, pending));
    }
    J::R(kind, out)
}

fn drain_before(
    first: i64,
    comments: &mut std::vec::IntoIter<Comment>,
    pending: &mut Option<Comment>,
    out: &mut Vec<J>,
) {
    loop {
        let next = pending.take().or_else(|| comments.next());
        match next {
            Some(comment) if comment.start < first => out.push(J::C(comment)),
            other => {
                *pending = other;
                return;
            }
        }
    }
}

fn first(node: &J) -> Option<&Tok> {
    match node {
        J::T(t) => Some(t),
        J::R(_, children) => children.iter().find_map(first),
        _ => None,
    }
}

fn last(node: &J) -> Option<&Tok> {
    match node {
        J::T(t) => Some(t),
        J::R(_, children) => children.iter().rev().find_map(last),
        _ => None,
    }
}

fn first_empty(node: &J) -> Option<&Tok> {
    match node {
        J::E(_, t) => Some(t),
        J::R(_, children) => children.iter().find_map(first_empty),
        _ => None,
    }
}

/// The span of a rule, as `SyntaxSpans.span` computes it; an empty rule sits on the token after it.
fn rule_span(node: &J) -> Span {
    match (first(node), last(node)) {
        (Some(start), Some(stop)) => span_between(start, stop),
        _ => first_empty(node).map_or(Span::NOWHERE, empty_span),
    }
}

/// The span of a rule that matched nothing: the first column of the token after it.
fn empty_span(token: &Tok) -> Span {
    let start = usize::try_from(token.start).unwrap_or(0);
    Span::new(
        token.line,
        token.col + 1,
        token.line,
        token.col + 1,
        start,
        start,
    )
    .unwrap_or(Span::NOWHERE)
}

/// Converts the rebuilt tree: tokens and comments carry their text, rules their children.
pub(super) fn convert(node: &J, src: &Src) -> SyntaxNode {
    match node {
        J::T(token) => {
            let mut leaf = SyntaxNode::leaf(token.kind.clone(), token_span(token));
            leaf.fields
                .insert("text".to_string(), text_of(token, src).to_string());
            leaf
        }
        J::C(comment) => {
            let mut leaf = SyntaxNode::leaf("comment", comment.span);
            leaf.fields.insert("text".to_string(), comment.text.clone());
            leaf
        }
        J::E(kind, token) => SyntaxNode::leaf(*kind, empty_span(token)),
        J::R(kind, children) => SyntaxNode {
            kind: (*kind).to_string(),
            span: rule_span(node),
            fields: ward_analysis_api::domain::ir::Fields::default(),
            children: children.iter().map(|child| convert(child, src)).collect(),
        },
    }
}

fn text_of<'a>(token: &Tok, src: &Src<'a>) -> &'a str {
    if token.eof {
        "<EOF>"
    } else {
        src.slice(token.start, token.stop)
    }
}
