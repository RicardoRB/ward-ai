//! Tokens and positions: what `SyntaxSpans` reads from an ANTLR token.

use tree_sitter::Node;
use std::cell::RefCell;
use ward_analysis_api::domain::ir::{Kind, KindNames, Span, SyntaxNode};
use ward_analysis_api::domain::port::NodeCount;

/// A token with the fields `SyntaxSpans` reads: start line, 0-based code-point column, and code-point
/// start and stop indexes (stop inclusive, so an empty token has stop = start - 1).
#[derive(Clone, Debug)]
pub(crate) struct Tok {
    pub(crate) kind: Kind,
    pub(crate) line: usize,
    pub(crate) col: usize,
    pub(crate) start: i64,
    pub(crate) stop: i64,
    pub(crate) eof: bool,
}

pub(crate) enum N {
    Rule(Kind, Vec<N>),
    Tok(Tok),
}

/// The most syntax nodes a parse may build, counted where a builder makes its nodes (#1250). A
/// parse that only measures a file stops building at the limit, so it never holds a tree that is
/// already known to be over it. It is a value of the parse, not shared state.
#[derive(Debug)]
pub(crate) struct Budget {
    made: std::cell::Cell<u64>,
    max: u64,
    keep: bool,
}

impl Budget {
    /// A budget no tree can pass: the parse that analyses.
    pub(crate) const fn unlimited() -> Self {
        Self::up_to(u64::MAX)
    }

    /// A budget of `max` nodes.
    pub(crate) const fn up_to(max: u64) -> Self {
        Self {
            made: std::cell::Cell::new(0),
            max,
            keep: true,
        }
    }

    /// A budget of `max` nodes that keeps the nodes, or only counts them.
    pub(crate) const fn of(max: u64, counting: bool) -> Self {
        if counting { Self::counting(max) } else { Self::up_to(max) }
    }

    /// A budget of `max` nodes for a parse that only counts: the builders count each node but keep
    /// none of them, so the memory of a measure does not grow with the tree (#1294).
    pub(crate) const fn counting(max: u64) -> Self {
        Self {
            made: std::cell::Cell::new(0),
            max,
            keep: false,
        }
    }

    /// Counts `nodes` more and says whether the builder keeps the node: it does while the count is
    /// within the limit, unless the parse only counts.
    pub(crate) fn hold(&self, nodes: u64) -> bool {
        self.spend(nodes) && self.keep
    }

    /// Counts `nodes` more; false once the count is over the limit, when the builder must stop
    /// making nodes and drop what it holds.
    pub(crate) fn spend(&self, nodes: u64) -> bool {
        if self.exceeded() {
            return false;
        }
        let made = self.made.get().saturating_add(nodes);
        self.made.set(made);
        made <= self.max
    }

    /// Whether the count went over the limit.
    pub(crate) fn exceeded(&self) -> bool {
        self.made.get() > self.max
    }

    /// The nodes counted so far.
    pub(crate) fn made(&self) -> u64 {
        self.made.get()
    }
}

/// The count a measuring parse reports: the nodes of the tree, or the nodes the builder counted
/// when it kept none, or over `max` when it stopped. A file that does not parse has the one node of
/// its empty tree.
pub(crate) fn counted(shaped: Result<Shaped, (usize, usize)>, max: u64) -> NodeCount {
    match shaped {
        Ok((Some(tree), _)) => NodeCount::Within(tree.node_count()),
        Ok((None, made)) if made <= max => NodeCount::Within(made),
        Ok((None, _)) => NodeCount::Over,
        Err(_) => NodeCount::Within(1),
    }
}

/// What a shaping pass made of a file: its tree, or none when the builder stopped at the limit or
/// only counted, and how many nodes it had counted when it ended.
pub(crate) type Shaped = (Option<SyntaxNode>, u64);

pub(crate) struct Src<'a> {
    pub(crate) text: &'a str,
    pub(crate) budget: Budget,
    pub(crate) u16: Vec<i64>,
    line_starts: Vec<usize>,
    /// Byte offset of each code point, plus the length of the text at the end.
    cp_bytes: Vec<usize>,
    /// The token kinds of this parse, each name made once for all the tokens of that kind.
    kinds: RefCell<KindNames>,
}

// Construction, positions and tokens.
impl<'a> Src<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self::within(text, Budget::unlimited())
    }

    /// The source of a parse that may build at most `budget` nodes.
    pub(crate) fn within(text: &'a str, budget: Budget) -> Self {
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
            budget,
            u16,
            line_starts,
            cp_bytes,
            kinds: RefCell::default(),
        }
    }

    /// 1-based line and 0-based code-point column of a byte offset.
    pub(crate) fn pos(&self, byte: usize) -> (usize, usize) {
        let line = self.line_starts.partition_point(|&start| start <= byte) - 1;
        (
            line + 1,
            (self.u16[byte] - self.u16[self.line_starts[line]]) as usize,
        )
    }

    /// The kind named `name`, shared by every token of that kind in this parse.
    pub(crate) fn kind(&self, name: &str) -> Kind {
        self.kinds.borrow_mut().kind(name)
    }

    pub(crate) fn tok(&self, kind: impl AsRef<str>, start: usize, end: usize) -> Tok {
        let (line, col) = self.pos(start);
        Tok {
            kind: self.kind(kind.as_ref()),
            line,
            col,
            start: self.u16[start],
            stop: self.u16[end] - 1,
            eof: false,
        }
    }

    /// The end-of-file token.
    pub(crate) fn eof(&self) -> Tok {
        let len = self.text.len();
        let (line, col) = self.pos(len);
        Tok {
            kind: "EOF".into(),
            line,
            col,
            start: self.u16[len],
            stop: self.u16[len] - 1,
            eof: true,
        }
    }

    /// The token an empty rule starts on: the first of `leaves` (byte ranges) at or after `byte`,
    /// or the end of the file.
    pub(crate) fn token_from(&self, leaves: &[(usize, usize)], byte: usize) -> Tok {
        let i = leaves.partition_point(|&(s, _)| s < byte);
        match leaves.get(i) {
            Some(&(s, e)) => self.tok("", s, e),
            None => self.eof(),
        }
    }

    /// The code-point start and the span of the comment `text` that begins at byte `s`, as
    /// `SyntaxSpans.comment` computes them (the end column counts UTF-16 units, as Java's
    /// `String.length` does).
    pub(crate) fn comment_span(&self, s: usize, text: &str) -> (i64, Span) {
        let (line, col) = self.pos(s);
        let newlines = text.matches('\n').count();
        let end_col = match text.rfind('\n') {
            None => col + text.encode_utf16().count(),
            Some(after) => text[after + 1..].encode_utf16().count().max(1),
        };
        let start = self.u16[s];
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
        (start, span)
    }
}

// The text of tokens and nodes.
impl<'a> Src<'a> {
    /// The text of a token: `<EOF>` for the end of the file.
    pub(crate) fn token_text(&self, token: &Tok) -> &'a str {
        if token.eof {
            "<EOF>"
        } else {
            self.slice(token.start, token.stop)
        }
    }

    /// The text of code points `start..=stop`, empty for an empty or out-of-range token.
    pub(crate) fn slice(&self, start: i64, stop: i64) -> &'a str {
        let last = self.cp_bytes.len() - 1;
        let from = usize::try_from(start).unwrap_or(0).min(last);
        let to = usize::try_from(stop + 1).unwrap_or(0).min(last);
        if to <= from {
            ""
        } else {
            &self.text[self.cp_bytes[from]..self.cp_bytes[to]]
        }
    }

    pub(crate) fn text(&self, node: Node) -> &'a str {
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
pub(crate) fn token_span(t: &Tok) -> Span {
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

pub(crate) fn first(node: &N) -> Option<&Tok> {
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
pub(crate) fn rule_span(node: &N) -> Span {
    match (first(node), last(node)) {
        (Some(start), Some(stop)) => span_between(start, stop),
        _ => Span::NOWHERE,
    }
}

/// The span from `start` to `stop`; a rule that consumed nothing sits on `start`.
pub(crate) fn span_between(start: &Tok, stop: &Tok) -> Span {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_counting_budget_counts_every_node_and_keeps_none() {
        let budget = Budget::counting(10);
        assert!(!budget.hold(4) && !budget.hold(4));
        assert_eq!(budget.made(), 8);
        assert!(!budget.exceeded());
        assert!(!budget.hold(4) && budget.exceeded());
    }

    #[test]
    fn a_keeping_budget_keeps_nodes_until_the_limit() {
        let budget = Budget::up_to(10);
        assert!(budget.hold(4) && budget.hold(6));
        assert!(!budget.hold(1) && budget.exceeded());
    }

    #[test]
    fn a_counted_tree_less_parse_is_within_or_over_the_limit() {
        assert_eq!(counted(Ok((None, 10)), 10), NodeCount::Within(10));
        assert_eq!(counted(Ok((None, 11)), 10), NodeCount::Over);
    }
}
