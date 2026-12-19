//! The rebuilt ANTLR tree that the Java and Kotlin shape passes share: rule nodes, tokens, comments
//! and empty rules, and how they become the `SyntaxNode` of the analysis API.

use crate::infrastructure::source::{Src, Tok, span_between, token_span};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// A comment on the hidden channel.
#[derive(Clone)]
pub(crate) struct Comment {
    /// Code-point index of its first character.
    pub(crate) start: i64,
    pub(crate) span: Span,
    pub(crate) text: String,
}

#[derive(Clone)]
pub(crate) enum J {
    R(&'static str, Vec<J>),
    T(Tok),
    C(Comment),
    /// A rule that matched nothing, with the token after it (ANTLR's start token).
    E(&'static str, Tok),
}

/// A comment between bytes `s` and `e`, with the span `SyntaxSpans.comment` gives it (columns
/// count UTF-16 units, as Java's `String.length` does).
pub(crate) fn comment(src: &Src, s: usize, e: usize) -> Comment {
    // LINE_COMMENT stops before \r; tree-sitter keeps it.
    let text = src.text[s..e].trim_end_matches('\r');
    let (line, col) = src.pos(s);
    let newlines = text.matches('\n').count();
    let end_col = match text.rfind('\n') {
        None => col + text.encode_utf16().count(),
        Some(after) => text[after + 1..].encode_utf16().count().max(1),
    };
    let start = src.u16[s];
    let end = start + i64::try_from(text.chars().count()).unwrap_or(0);
    let span = Span::new(
        line,
        col + 1,
        line + newlines,
        end_col,
        usize::try_from(start).unwrap_or(0),
        usize::try_from(end).unwrap_or(0),
    )
    .unwrap_or(Span::NOWHERE);
    Comment {
        start,
        span,
        text: text.to_string(),
    }
}

/// A rule node. It counts itself and the tokens it holds against the budget of `src`; once that
/// is spent the node is empty and drops its children, so a measuring parse frees what it built.
pub(crate) fn r(src: &Src, kind: &'static str, children: Vec<J>) -> J {
    let held = children.iter().filter(|c| matches!(c, J::T(_) | J::E(..))).count() as u64;
    // An `UNPLACED` group is not a node of the tree: its children join its parent.
    let own = u64::from(kind != UNPLACED);
    if src.budget.hold(own + held) {
        J::R(kind, children)
    } else {
        J::R(kind, Vec::new())
    }
}

fn first_index(node: &J) -> Option<i64> {
    match node {
        J::T(t) | J::E(_, t) => Some(t.start),
        J::C(_) => None,
        J::R(_, children) => children.iter().find_map(first_index),
    }
}

/// The kind of a group whose nodes were parsed again on their own, as the arguments of a Rust std macro statement are in
/// 0.12.x: a comment before one of them goes before it, a comment inside one waits for the next node after the group,
/// and the group's nodes join its parent.
pub(crate) const UNPLACED: &str = "#unplaced";

/// Puts each comment before the outermost node that starts at the token after it, as
/// `SyntaxTreeMapper.commentsBefore` does.
pub(crate) fn place(
    node: J,
    comments: &mut std::vec::IntoIter<Comment>,
    pending: &mut Option<Comment>,
) -> J {
    let J::R(kind, children) = node else {
        return node;
    };
    let mut out = Vec::with_capacity(children.len());
    for child in children {
        if let J::R(UNPLACED, kids) = child {
            for kid in kids {
                if let Some(first) = first_index(&kid) {
                    drain_before(first, comments, pending, &mut out);
                }
                out.push(unwrapped(kid));
            }
            continue;
        }
        if let Some(first) = first_index(&child) {
            drain_before(first, comments, pending, &mut out);
        }
        out.push(place(child, comments, pending));
    }
    J::R(kind, out)
}

/// `node` with the nodes of every `UNPLACED` group in it joined to the group's parent.
fn unwrapped(node: J) -> J {
    let J::R(kind, children) = node else {
        return node;
    };
    let mut out = Vec::with_capacity(children.len());
    for child in children {
        match child {
            J::R(UNPLACED, kids) => out.extend(kids.into_iter().map(unwrapped)),
            other => out.push(unwrapped(other)),
        }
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
        _ => first_empty(node).map_or(Span::NOWHERE, |t| span_between(t, t)),
    }
}

/// Converts the rebuilt tree: tokens and comments carry their text, rules their children.
pub(crate) fn convert(node: &J, src: &Src) -> SyntaxNode {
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
        J::E(kind, token) => SyntaxNode::leaf(*kind, span_between(token, token)),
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
