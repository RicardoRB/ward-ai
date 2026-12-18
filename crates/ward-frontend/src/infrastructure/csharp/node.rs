//! The rebuilt tree: rule nodes, tokens, comments, skipped sections and empty rules, and how they
//! become the `SyntaxNode` of the analysis API.

use crate::infrastructure::source::{Src, Tok, span_between, token_span};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// A comment on the hidden channel, or the text of a false conditional branch.
pub(super) struct Comment {
    /// Code-point index of its first character.
    pub(super) start: i64,
    pub(super) span: Span,
    pub(super) text: String,
    /// `comment` or `skipped`; the text sits under the field of the same name for `skipped`.
    pub(super) kind: &'static str,
}

pub(super) enum J {
    R(&'static str, Vec<J>),
    T(Tok),
    /// A token whose text the lexer rewrote (the interpolated-string parts).
    W(Tok, String),
    C(Comment),
    /// A rule that matched nothing, with the token after it (ANTLR's start token).
    E(&'static str, Tok),
}

/// A rule node. It counts itself and the tokens it holds against the budget of `src`; once that
/// is spent the node is empty and drops its children, so a measuring parse frees what it built.
pub(super) fn r(src: &Src, kind: &'static str, children: Vec<J>) -> J {
    let held = children.iter().filter(|c| matches!(c, J::T(_) | J::W(..) | J::E(..))).count() as u64;
    if src.budget.spend(1 + held) {
        J::R(kind, children)
    } else {
        J::R(kind, Vec::new())
    }
}

fn first_index(node: &J) -> Option<i64> {
    match node {
        J::T(t) | J::W(t, _) | J::E(_, t) => Some(t.start),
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
        J::T(t) | J::W(t, _) => Some(t),
        J::R(_, children) => children.iter().find_map(first),
        _ => None,
    }
}

fn last(node: &J) -> Option<&Tok> {
    match node {
        J::T(t) | J::W(t, _) => Some(t),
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
        _ => first_empty(node).map_or(Span::NOWHERE, |t| span_between(t, t)),
    }
}

/// Converts the rebuilt tree: tokens and comments carry their text, rules their children.
pub(super) fn convert(node: &J, src: &Src) -> SyntaxNode {
    match node {
        J::T(token) => leaf(token, text_of(token, src)),
        J::W(token, text) => leaf(token, text),
        J::C(comment) => {
            let mut leaf = SyntaxNode::leaf(comment.kind, comment.span);
            let field = if comment.kind == "skipped" { "skipped" } else { "text" };
            leaf.fields.insert(field.to_string(), comment.text.clone());
            leaf
        }
        J::E(kind, token) => SyntaxNode::leaf(*kind, span_between(token, token)),
        J::R(kind, children) => SyntaxNode {
            kind: (*kind).to_string(),
            span: rule_span(node),
            fields: ward_analysis_api::domain::ir::Fields::default(),
            children: children.iter().map(|child| convert(child, src)).collect(),
        },
    }
}

fn leaf(token: &Tok, text: &str) -> SyntaxNode {
    let mut leaf = SyntaxNode::leaf(token.kind.clone(), token_span(token));
    leaf.fields.insert("text".to_string(), text.to_string());
    leaf
}

fn text_of<'a>(token: &Tok, src: &Src<'a>) -> &'a str {
    if token.eof {
        "<EOF>"
    } else {
        src.slice(token.start, token.stop)
    }
}
