//! Matches the brackets of the tokens and tells where a statement ends and where its next line
//! continues it, from the tokens before and after a line break.

use super::kinds::Kind;
use super::parse::Token;

/// What a bracket does to the indent of its lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FrameKind {
    /// The whole file.
    Root,
    /// Brackets that add no indent: they open and close on one line, or hug a later opener.
    Plain,
    /// Brackets that indent their lines.
    Indent,
    /// Brackets that indent their lines and whose first item starts on the opening line.
    Hugging,
    /// The rest of a statement that continues on a new line, such as a method chain.
    Continuation,
}

const fn is_opener(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Open | Kind::LeftBrace | Kind::AngleOpen | Kind::QualifiedOpen
    )
}

/// Whether a token closes a bracket, a generic angle included.
pub(super) const fn is_closer(kind: Kind) -> bool {
    matches!(kind, Kind::Close | Kind::RightBrace | Kind::AngleClose)
}

pub(super) struct Boundaries<'a> {
    tokens: &'a [Token],
    kinds: &'a [Kind],
    closes: Vec<Option<usize>>,
    opens: Vec<Option<usize>>,
}

// Brackets and the code around a boundary.
impl<'a> Boundaries<'a> {
    /// Matches round, square and curly brackets and generic angles.
    pub(super) fn new(tokens: &'a [Token], kinds: &'a [Kind]) -> Self {
        let mut closes = vec![None; kinds.len()];
        let mut opens = vec![None; kinds.len()];
        let mut open = Vec::new();
        for (index, &kind) in kinds.iter().enumerate() {
            if is_opener(kind) {
                open.push(index);
            } else if is_closer(kind)
                && let Some(opener) = open.pop()
            {
                closes[opener] = Some(index);
                opens[index] = Some(opener);
            }
        }
        Self {
            tokens,
            kinds,
            closes,
            opens,
        }
    }

    pub(super) fn is_closer(&self, index: usize) -> bool {
        is_closer(self.kinds[index])
    }

    /// The closing bracket of an opener.
    pub(super) fn close_for(&self, index: usize) -> Option<usize> {
        self.closes[index]
    }

    fn spans_lines(&self, index: usize) -> bool {
        self.closes[index].is_some_and(|close| self.tokens[index].line != self.tokens[close].line)
    }

    /// Whether another bracket that opens on the same line also spans lines, so that only the
    /// last of them indents, as in a call that ends its line with a closure body.
    fn opens_spanning_later(&self, index: usize) -> bool {
        let line = self.tokens[index].line;
        for later in index + 1..self.tokens.len() {
            if self.tokens[later].line != line {
                return false;
            }
            if self.spans_lines(later) {
                return true;
            }
        }
        false
    }

    /// The nearest code token at or before a position, comments skipped.
    pub(super) fn last_code(&self, from: Option<usize>) -> Option<usize> {
        (0..=from?).rev().find(|&i| self.kinds[i] != Kind::Comment)
    }

    /// The nearest code token at or after a position, comments skipped.
    pub(super) fn next_code(&self, from: usize) -> Option<usize> {
        (from..self.tokens.len()).find(|&i| self.kinds[i] != Kind::Comment)
    }
}

// Classifying boundaries.
impl<'a> Boundaries<'a> {
    /// Whether a line break between two code tokens starts a new statement or item.
    pub(super) fn is_boundary(&self, before: Option<usize>, after: Option<usize>) -> bool {
        let (Some(before), Some(after)) = (before, after) else {
            return true;
        };
        let next = self.tokens[after].text.as_str();
        if matches!(next, "{" | "where" | "else") || self.kinds[after] == Kind::PatternBar {
            return true;
        }
        match self.kinds[before] {
            Kind::Semi | Kind::LeftBrace | Kind::Open | Kind::Comma | Kind::AngleOpen => true,
            Kind::RightBrace => !matches!(self.kinds[after], Kind::Dot | Kind::Binary),
            _ => self.is_attribute_end(before),
        }
    }

    /// A chain after a call or block whose line starts with its closing bracket keeps the indent.
    pub(super) fn joins_multiline(&self, before: Option<usize>, after: Option<usize>) -> bool {
        let (Some(before), Some(after)) = (before, after) else {
            return false;
        };
        if self.kinds[after] != Kind::Dot || !self.is_closer(before) {
            return false;
        }
        self.opens[before].is_some_and(|opener| {
            self.tokens[opener].line != self.tokens[before].line
                && self.is_closer(self.first_on_line(before))
        })
    }

    /// Whether a token is an assignment-like operator, after which a statement part continues.
    pub(super) fn is_assignment(&self, index: Option<usize>) -> bool {
        index.is_some_and(|i| {
            self.kinds[i] == Kind::Binary
                && matches!(
                    self.tokens[i].text.as_str(),
                    "=" | "=>" | "+=" | "-=" | "*=" | "/=" | "%="
                )
        })
    }

    /// Plain when the bracket opens and closes on one line or hugs a later opener, otherwise it
    /// indents.
    pub(super) fn frame_kind(&self, index: usize) -> FrameKind {
        if !self.spans_lines(index) || self.opens_spanning_later(index) {
            return FrameKind::Plain;
        }
        if self.kinds[index] == Kind::LeftBrace {
            return FrameKind::Indent;
        }
        let same_line = index + 1 < self.tokens.len()
            && self.tokens[index + 1].line == self.tokens[index].line;
        if same_line { FrameKind::Hugging } else { FrameKind::Indent }
    }

    fn is_attribute_end(&self, index: usize) -> bool {
        let Some(opener) = self.opens[index] else {
            return false;
        };
        if self.kinds[index] != Kind::Close || opener < 1 || self.tokens[index].text != "]" {
            return false;
        }
        self.kinds[opener - 1] == Kind::Pound
            || opener >= 2
            && self.kinds[opener - 2] == Kind::Pound
            && self.kinds[opener - 1] == Kind::Prefix
    }

    fn first_on_line(&self, index: usize) -> usize {
        let mut first = index;
        while first > 0 && self.tokens[first - 1].line == self.tokens[index].line {
            first -= 1;
        }
        first
    }
}
