//! The rebuilt ANTLR tree that the shape passes of the ANTLR-based frontends share: its nodes, where
//! a comment goes, how a rule gets its span, and how the tree becomes the `SyntaxNode` of the
//! analysis API.

use crate::infrastructure::source::{Shaped, Src, Tok, span_between, token_span};
use ward_analysis_api::domain::ir::{Fields, Span, SyntaxNode};

/// The kind of a group whose nodes were parsed again on their own, as the arguments of a Rust std
/// macro statement are in 0.12.x: a comment before one of them goes before it, a comment inside one
/// waits for the next node after the group, and the group's nodes join its parent.
pub(crate) const UNPLACED: &str = "#unplaced";

/// A comment on the hidden channel, or the text of a false conditional branch.
#[derive(Clone)]
pub(crate) struct Comment {
    /// Code-point index of its first character.
    pub(crate) start: i64,
    pub(crate) span: Span,
    pub(crate) text: String,
    /// `comment` or `skipped`; the text sits under the field of the same name for `skipped`.
    pub(crate) kind: &'static str,
}

impl Comment {
    /// The comment `text` that begins at byte `s`, with the span `SyntaxSpans.comment` gives it.
    pub(crate) fn at(src: &Src, s: usize, text: &str, kind: &'static str) -> Self {
        let (start, span) = src.comment_span(s, text);
        Self {
            start,
            span,
            text: text.to_string(),
            kind,
        }
    }
}

/// A node of the rebuilt tree.
#[derive(Clone)]
pub(crate) enum J {
    R(&'static str, Vec<J>),
    T(Tok),
    /// A token whose text the lexer rewrote (the interpolated-string parts).
    W(Tok, String),
    C(Comment),
    /// A rule that matched nothing, with the token after it (ANTLR's start token).
    E(&'static str, Tok),
}

impl J {
    /// An empty rule whose start token is the first of `leaves` at or after `byte`.
    pub(crate) fn empty(src: &Src, leaves: &[(usize, usize)], kind: &'static str, byte: usize) -> J {
        J::E(kind, src.token_from(leaves, byte))
    }

    /// The token of a leaf, with the text its lexer rewrote when it did.
    fn token(&self) -> Option<&Tok> {
        match self {
            J::T(t) | J::W(t, _) => Some(t),
            _ => None,
        }
    }

    fn first_index(&self) -> Option<i64> {
        match self {
            J::T(t) | J::W(t, _) | J::E(_, t) => Some(t.start),
            J::C(_) => None,
            J::R(_, children) => children.iter().find_map(J::first_index),
        }
    }

    fn first(&self) -> Option<&Tok> {
        match self {
            J::R(_, children) => children.iter().find_map(J::first),
            other => other.token(),
        }
    }

    fn last(&self) -> Option<&Tok> {
        match self {
            J::R(_, children) => children.iter().rev().find_map(J::last),
            other => other.token(),
        }
    }

    fn first_empty(&self) -> Option<&Tok> {
        match self {
            J::E(_, t) => Some(t),
            J::R(_, children) => children.iter().find_map(J::first_empty),
            _ => None,
        }
    }

    /// The span of a rule, as `SyntaxSpans.span` computes it; an empty rule sits on the token
    /// after it.
    fn rule_span(&self, empty: fn(&Tok) -> Span) -> Span {
        match (self.first(), self.last()) {
            (Some(start), Some(stop)) => span_between(start, stop),
            _ => self.first_empty().map_or(Span::NOWHERE, empty),
        }
    }

    /// The node with the nodes of every `UNPLACED` group in it joined to the group's parent.
    fn flatten(self) -> J {
        let J::R(kind, children) = self else {
            return self;
        };
        let mut out = Vec::with_capacity(children.len());
        for child in children {
            match child {
                J::R(UNPLACED, kids) => out.extend(kids.into_iter().map(J::flatten)),
                other => out.push(other.flatten()),
            }
        }
        J::R(kind, out)
    }
}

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
                drain_before_node(&kid, comments, pending, &mut out);
                out.push(kid.flatten());
            }
            continue;
        }
        drain_before_node(&child, comments, pending, &mut out);
        out.push(place(child, comments, pending));
    }
    J::R(kind, out)
}

fn drain_before_node(
    node: &J,
    comments: &mut std::vec::IntoIter<Comment>,
    pending: &mut Option<Comment>,
    out: &mut Vec<J>,
) {
    if let Some(first) = node.first_index() {
        drain_before(first, comments, pending, out);
    }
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

/// Counts `comments` against the budget of `src` and puts each before the node it precedes.
pub(crate) fn place_comments(src: &Src, shaped: J, comments: Vec<Comment>) -> J {
    src.budget.spend(comments.len() as u64);
    place(shaped, &mut comments.into_iter(), &mut None)
}

/// What a shaping pass makes of the placed tree: nothing but the count when the parse only counts
/// or the tree went over the limit, else the converted tree and the count.
pub(crate) fn finished(placed: &J, src: &Src, counting: bool, empty: fn(&Tok) -> Span) -> Shaped {
    if counting || src.budget.exceeded() {
        return (None, src.budget.made());
    }
    (Some(convert(placed, src, empty)), src.budget.made())
}

/// Converts the rebuilt tree: tokens and comments carry their text, rules their children. A rule
/// that matched nothing sits where `empty` puts the token after it.
pub(crate) fn convert(node: &J, src: &Src, empty: fn(&Tok) -> Span) -> SyntaxNode {
    match node {
        J::T(token) => leaf(token, src.token_text(token)),
        J::W(token, text) => leaf(token, text),
        J::C(comment) => {
            let mut leaf = SyntaxNode::leaf(comment.kind, comment.span);
            let field = if comment.kind == "skipped" { "skipped" } else { "text" };
            leaf.fields.insert(field, comment.text.clone());
            leaf
        }
        J::E(kind, token) => SyntaxNode::leaf(*kind, empty(token)),
        J::R(kind, children) => SyntaxNode {
            kind: (*kind).into(),
            span: node.rule_span(empty),
            fields: Fields::default(),
            children: children.iter().map(|child| convert(child, src, empty)).collect(),
        },
    }
}

fn leaf(token: &Tok, text: &str) -> SyntaxNode {
    let mut leaf = SyntaxNode::leaf(token.kind.clone(), token_span(token));
    leaf.fields.insert("text", text.to_string());
    leaf
}

/// The span of a rule that matched nothing: the empty span on the token after it.
pub(crate) fn on_token(token: &Tok) -> Span {
    span_between(token, token)
}

/// The span of a rule that matched nothing: the first column of the token after it.
pub(crate) fn at_start(token: &Tok) -> Span {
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
