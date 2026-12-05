//! Reads a statement as a flat list of tokens: ranges, calls and the words they mention.

use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const OPEN: [&str; 3] = ["(", "[", "{"];
const CLOSE: [&str; 3] = [")", "]", "}"];

/// A half-open range of token indexes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub from: usize,
    pub to: usize,
}

impl Range {
    pub const fn new(from: usize, to: usize) -> Self {
        Self { from, to }
    }
}

/// A call `name(arguments)` over a token list.
#[derive(Clone, Debug)]
pub struct Call {
    pub callee: String,
    pub arguments: Vec<Range>,
    pub name: Range,
}

/// The span from the first token of `range` to the last.
#[must_use]
pub fn span(tokens: &[&SyntaxNode], range: Range) -> Span {
    let start = tokens[range.from].span;
    let end = tokens[range.to - 1].span;
    Span::new(
        start.start_line(),
        start.start_column(),
        end.end_line(),
        end.end_column(),
        start.start_offset(),
        end.end_offset(),
    )
    .unwrap_or(start)
}

fn depth_step(token: &str) -> i32 {
    if OPEN.contains(&token) {
        1
    } else if CLOSE.contains(&token) {
        -1
    } else {
        0
    }
}

/// The parts of `range` between the top-level tokens that spell `word`.
#[must_use]
pub fn split(tokens: &[String], range: Range, word: &str) -> Vec<Range> {
    let mut cuts = Vec::new();
    let mut depth = 0;
    for (index, token) in tokens.iter().enumerate().take(range.to).skip(range.from) {
        depth += depth_step(token);
        if depth == 0 && token == word {
            cuts.push(index);
        }
    }
    let mut starts = vec![range.from];
    starts.extend(cuts.iter().map(|cut| cut + 1));
    let mut ends = cuts;
    ends.push(range.to);
    starts
        .into_iter()
        .zip(ends)
        .map(|(from, to)| Range::new(from, to))
        .collect()
}

/// Whether `word` appears in `range` outside every bracket.
#[must_use]
pub fn has(tokens: &[String], range: Range, word: &str) -> bool {
    split(tokens, range, word).len() > 1
}

/// `range` without the parentheses that wrap all of it.
#[must_use]
pub fn unwrapped(tokens: &[String], range: Range) -> Range {
    let wrapped = range.to - range.from > 2
        && tokens[range.from] == "("
        && close_of(tokens, range.from) == Some(range.to - 1);
    if wrapped {
        unwrapped(tokens, Range::new(range.from + 1, range.to - 1))
    } else {
        range
    }
}

/// The index of the bracket that closes the one at `open`.
#[must_use]
pub fn close_of(tokens: &[String], open: usize) -> Option<usize> {
    let mut depth = 0;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        depth += depth_step(token);
        if depth == 0 {
            return Some(index);
        }
    }
    None
}

/// The call that `range` is, when it is exactly one.
#[must_use]
pub fn call(tokens: &[String], range: Range) -> Option<Call> {
    let whole = unwrapped(tokens, range);
    let open = callee_end(tokens, whole)?;
    if close_of(tokens, open) != Some(whole.to - 1) {
        return None;
    }
    let inside = Range::new(open + 1, whole.to - 1);
    let arguments = if inside.to > inside.from {
        split(tokens, inside, ",")
    } else {
        Vec::new()
    };
    Some(Call {
        callee: tokens[whole.from..open].concat(),
        arguments,
        name: Range::new(whole.from, open),
    })
}

fn callee_end(tokens: &[String], whole: Range) -> Option<usize> {
    let mut index = whole.from;
    while index < whole.to && super::super::syntax::is_identifier(&tokens[index]) {
        index += 1;
        if index >= whole.to || tokens[index] != "." {
            break;
        }
        index += 1;
    }
    let named = index > whole.from && super::super::syntax::is_identifier(&tokens[index - 1]);
    (named && index < whole.to && tokens[index] == "(").then_some(index)
}

/// Whether a token of `range` is one of `names` and is not an attribute.
#[must_use]
pub fn mentions(tokens: &[String], range: Range, names: &HashSet<String>) -> bool {
    (range.from..range.to)
        .any(|index| names.contains(&tokens[index]) && (index == 0 || tokens[index - 1] != "."))
}

/// The span from the start of `start` to the end of `end`.
#[must_use]
pub fn join(start: Span, end: Span) -> Span {
    Span::new(
        start.start_line(),
        start.start_column(),
        end.end_line(),
        end.end_column(),
        start.start_offset(),
        end.end_offset(),
    )
    .unwrap_or(start)
}

/// The empty span at the start of `span`.
#[must_use]
pub fn empty_at_start(span: Span) -> Span {
    Span::new(
        span.start_line(),
        span.start_column(),
        span.start_line(),
        span.start_column(),
        span.start_offset(),
        span.start_offset(),
    )
    .unwrap_or(span)
}

/// The concatenated text of the tokens under `node`.
#[must_use]
pub fn joined_text(node: &SyntaxNode) -> String {
    super::super::syntax::words(node).concat()
}
