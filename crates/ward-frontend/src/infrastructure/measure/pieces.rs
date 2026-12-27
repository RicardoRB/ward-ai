//! Cuts the text into pieces, one at a time, and adds up their counts.

use super::scanner::{Context, Cut, Rank, Scanner};
use super::syntax::Syntax;
use crate::infrastructure::source::Shaped;
use ward_analysis_api::domain::port::NodeCount;

/// The nodes by which the count of one piece may differ from its share of the whole count: the
/// separator that is left out, the value that stands for a cut operand, and the body or the
/// `finally` that closes a cut block.
const TOLERANCE: u64 = 32;

/// The cuts tried for one piece before the file is counted whole.
const ATTEMPTS: usize = 4;

/// The share of a piece that its heads may take, as a divisor.
const HEAD_SHARE: usize = 4;

/// The deepest nesting at which a file is cut: deeper heads are too long to repeat.
const DEEPEST_CUT: usize = 200;

/// Where the next piece begins.
#[derive(Default)]
struct Start {
    at: usize,
    context: Context,
    /// The nodes of the context's skeleton, which each piece counts again.
    skeleton: u64,
}

/// One counted piece, and where the next one begins unless it was the last.
struct Piece {
    nodes: u64,
    next: Option<Start>,
}

pub(super) struct Pieces<'a, P> {
    text: &'a str,
    max: u64,
    syntax: Syntax,
    parse: &'a P,
    scanner: Scanner<'a>,
    read: usize,
    total: u64,
    tolerance: u64,
}

impl<'a, P> Pieces<'a, P>
where
    P: Fn(&str, u64) -> Result<Shaped, (usize, usize)>,
{
    pub(super) fn new(text: &'a str, max: u64, syntax: Syntax, parse: &'a P) -> Self {
        let scanner = Scanner::new(text, syntax);
        Self { text, max, syntax, parse, scanner, read: 0, total: 0, tolerance: 0 }
    }

    pub(super) fn read(&self) -> usize {
        self.read
    }

    /// The count of the file, or none when the pieces cannot tell it: a piece did not parse, or
    /// the sum is too near the limit.
    pub(super) fn count(&mut self) -> Option<NodeCount> {
        let empty = self.nodes("", u64::MAX)?;
        self.total = empty;
        let mut start = Start { skeleton: empty, ..Start::default() };
        let mut pieces = 0_usize;
        loop {
            let piece = self.piece(&start)?;
            pieces += 1;
            self.total = self.total.saturating_add(piece.nodes).saturating_sub(start.skeleton);
            self.tolerance += TOLERANCE;
            if self.total.saturating_sub(self.tolerance) > self.max {
                log::debug!("event=nodes-over-in-pieces pieces={pieces} read={}", self.read);
                return Some(NodeCount::Over);
            }
            match piece.next {
                Some(next) => start = next,
                None => break,
            }
        }
        let within = self.total.saturating_add(self.tolerance) <= self.max;
        log::debug!("event=nodes-counted-in-pieces pieces={pieces} read={} near={}", self.read, !within);
        within.then_some(NodeCount::Within(self.total))
    }

    fn nodes(&self, text: &str, limit: u64) -> Option<u64> {
        match (self.parse)(text, limit) {
            Ok((Some(tree), _)) => Some(tree.node_count()),
            Ok((None, made)) => Some(made),
            Err(_) => None,
        }
    }

    /// The most nodes a piece can have before the file is over.
    fn room(&self, start: &Start) -> u64 {
        self.max
            .saturating_add(self.tolerance + TOLERANCE)
            .saturating_add(start.skeleton)
            .saturating_sub(self.total)
    }

    /// The piece that begins at `start`: it ends at the first cut of a few that gives a text the
    /// parser accepts.
    fn piece(&mut self, start: &Start) -> Option<Piece> {
        let mut from = start.at + self.syntax.piece;
        let mut to = start.at + 2 * self.syntax.piece;
        for _ in 0..ATTEMPTS {
            let Some((cut, context)) = self.choose(from, to) else {
                return self.last_piece(start);
            };
            if let Some(piece) = self.piece_to(start, cut, context) {
                return Some(piece);
            }
            from = self.scanner.position() + 1;
            to = from + self.syntax.piece;
        }
        log::debug!("event=node-piece-unread at={}", start.at);
        None
    }

    fn last_piece(&mut self, start: &Start) -> Option<Piece> {
        if self.scanner.broken() {
            return None;
        }
        let body = &self.text[start.at..];
        let text = start.context.around(body, &Context::default());
        self.read += body.len();
        let nodes = self.nodes(&text, self.room(start))?;
        Some(Piece { nodes, next: None })
    }

    fn piece_to(&mut self, start: &Start, cut: Cut, context: Context) -> Option<Piece> {
        let body = &self.text[start.at..cut.end];
        let text = start.context.around(body, &context);
        let room = self.room(start);
        self.read += body.len();
        let nodes = self.nodes(&text, room)?;
        // A piece over its room ends the count: no next piece needs a skeleton.
        let skeleton = if nodes > room { 0 } else { self.skeleton_nodes(&context)? };
        let next = Start { at: cut.resume, context, skeleton };
        Some(Piece { nodes, next: Some(next) })
    }

    /// The nodes of the skeleton of `context`; a `(` that must not stay empty is given a value.
    fn skeleton_nodes(&self, context: &Context) -> Option<u64> {
        self.nodes(&context.skeleton(), u64::MAX)
            .or_else(|| self.nodes(&context.filled_skeleton()?, u64::MAX))
    }

    /// Where the search for a better cut ends, when the best one so far is or is not at an
    /// operator.
    fn end_of_search(&self, to: usize, operator: bool) -> usize {
        if operator { to + self.syntax.piece } else { to }
    }

    /// The best cut that ends between `from` and `to`, or the first after `to` when there is none
    /// there: separators before operators, then the least nested, the strongest and the earliest.
    /// A cut at an operator is the riskiest, so a separator is looked for one piece further.
    fn choose(&mut self, from: usize, to: usize) -> Option<(Cut, Context)> {
        let mut best: Option<((bool, usize, Rank), Cut, Context)> = None;
        while let Some(cut) = self.scanner.next_cut() {
            if cut.end < from {
                continue;
            }
            if best.as_ref().is_some_and(|(found, ..)| cut.end > self.end_of_search(to, found.0)) {
                break;
            }
            let depth = self.scanner.depth();
            let key = (cut.rank >= Rank::Operator, depth, cut.rank);
            let better = best.as_ref().is_none_or(|(found, ..)| key < *found);
            if better && depth <= DEEPEST_CUT && self.scanner.head_bytes() <= self.syntax.piece / HEAD_SHARE {
                best = Some((key, cut, self.scanner.context(cut.rank)));
            }
            if best.as_ref().is_some_and(|(found, ..)| cut.end >= self.end_of_search(to, found.0)) {
                break;
            }
        }
        best.map(|(_, cut, context)| (cut, context))
    }
}
