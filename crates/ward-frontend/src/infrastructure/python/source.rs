//! Tokens and positions: what `SyntaxSpans` reads from an ANTLR token.

use tree_sitter::Node;
use ward_analysis_api::domain::ir::Span;

/// A token with the fields `SyntaxSpans` reads: start line, 0-based code-point column, and code-point
/// start and stop indexes (stop inclusive, so an empty token has stop = start - 1).
#[derive(Clone, Debug)]
pub(super) struct Tok {
    pub(super) kind: String,
    pub(super) line: usize,
    pub(super) col: usize,
    pub(super) start: i64,
    pub(super) stop: i64,
    pub(super) eof: bool,
}

pub(super) enum N {
    Rule(String, Vec<N>),
    Tok(Tok),
}

pub(super) struct Src<'a> {
    pub(super) text: &'a str,
    pub(super) u16: Vec<i64>,
    line_starts: Vec<usize>,
    /// Byte offset of each code point, plus the length of the text at the end.
    cp_bytes: Vec<usize>,
}

impl<'a> Src<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        let mut u16 = vec![0_i64; text.len() + 1];
        let mut index = 0_i64;
        for (byte, ch) in text.char_indices() {
            for slot in &mut u16[byte..byte + ch.len_utf8()] {
                *slot = index;
            }
            // ANTLR's CodePointCharStream counts code points, so an astral char is one column.
            index += 1;
        }
        u16[text.len()] = index;
        let mut line_starts = vec![0];
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            // Java's ANTLR CharStream counts \n only; \r alone does not start a line.
            if bytes[i] == b'\n' {
                line_starts.push(i + 1);
            }
            i += 1;
        }
        let mut cp_bytes: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
        cp_bytes.push(text.len());
        Src {
            text,
            u16,
            line_starts,
            cp_bytes,
        }
    }

    /// 1-based line and 0-based code-point column of a byte offset.
    pub(super) fn pos(&self, byte: usize) -> (usize, usize) {
        let line = self.line_starts.partition_point(|&start| start <= byte) - 1;
        (
            line + 1,
            (self.u16[byte] - self.u16[self.line_starts[line]]) as usize,
        )
    }

    pub(super) fn tok(&self, kind: String, start: usize, end: usize) -> Tok {
        let (line, col) = self.pos(start);
        Tok {
            kind,
            line,
            col,
            start: self.u16[start],
            stop: self.u16[end] - 1,
            eof: false,
        }
    }

    /// The text of code points `start..=stop`, empty for an empty or out-of-range token.
    pub(super) fn slice(&self, start: i64, stop: i64) -> &'a str {
        let last = self.cp_bytes.len() - 1;
        let from = usize::try_from(start).unwrap_or(0).min(last);
        let to = usize::try_from(stop + 1).unwrap_or(0).min(last);
        if to <= from {
            ""
        } else {
            &self.text[self.cp_bytes[from]..self.cp_bytes[to]]
        }
    }

    pub(super) fn text(&self, node: Node) -> &'a str {
        &self.text[node.byte_range()]
    }
}

fn width(t: &Tok) -> usize {
    usize::try_from(t.stop - t.start + 1).unwrap_or(1).max(1)
}

fn offset(index: i64) -> usize {
    usize::try_from(index).unwrap_or(0)
}

/// The span of one token, as `SyntaxSpans.token` computes it.
pub(super) fn token_span(t: &Tok) -> Span {
    let start = offset(t.start);
    span(
        [t.line, t.col + 1, t.line, t.col + width(t)],
        start,
        offset(t.stop + 1).max(start),
    )
}

fn span(lines: [usize; 4], start: usize, end: usize) -> Span {
    // A span that breaks the rules of `Span::new` falls back to the place of the first column.
    Span::new(
        lines[0].max(1),
        lines[1].max(1),
        lines[2].max(1),
        lines[3].max(1),
        start,
        end,
    )
    .unwrap_or(Span::NOWHERE)
}

pub(super) fn first(node: &N) -> Option<&Tok> {
    match node {
        N::Tok(t) => Some(t),
        N::Rule(_, children) => children.iter().find_map(first),
    }
}

fn last(node: &N) -> Option<&Tok> {
    match node {
        N::Tok(t) => Some(t),
        N::Rule(_, children) => children.iter().rev().find_map(last),
    }
}

/// The span of a rule, as `SyntaxSpans.span` computes it from its first and last token.
pub(super) fn rule_span(node: &N) -> Span {
    let (Some(start), Some(stop)) = (first(node), last(node)) else {
        return Span::NOWHERE;
    };
    let from = offset(start.start);
    let zero = span(
        [start.line, start.col + 1, start.line, start.col + 1],
        from,
        from,
    );
    if stop.stop < start.start {
        return zero;
    }
    let end_line = if stop.eof && stop.col == 0 && stop.line > start.line {
        stop.line - 1
    } else {
        stop.line
    };
    let end_col = if end_line == stop.line {
        stop.col + width(stop)
    } else {
        1
    };
    if end_line < start.line || (end_line == start.line && end_col < start.col + 1) {
        return zero;
    }
    span(
        [start.line, start.col + 1, end_line, end_col],
        from,
        offset(stop.stop + 1).max(from),
    )
}
