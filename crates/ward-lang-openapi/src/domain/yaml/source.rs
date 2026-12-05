//! The text of one document with the mapping from offsets to lines and columns.

use ward_analysis_api::domain::ir::Span;

/// The character that a file may start with and that is not part of the document.
const BYTE_ORDER_MARK: char = '\u{FEFF}';

/// A problem that stops the parser; it never leaves the module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Fail {
    /// What is wrong.
    pub(super) message: String,
    /// The code point offset of the problem.
    pub(super) offset: usize,
}

impl Fail {
    pub(super) fn new(message: impl Into<String>, offset: usize) -> Self {
        Self {
            message: message.into(),
            offset,
        }
    }
}

/// What a step of the parser gives back.
pub(super) type Res<T> = Result<T, Fail>;

/// The code points of a text and where its lines start. Offsets count code points.
pub(super) struct Source {
    pub(super) chars: Vec<char>,
    line_starts: Vec<usize>,
    pub(super) start: usize,
}

impl Source {
    pub(super) fn new(text: &str) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let start = usize::from(chars.first() == Some(&BYTE_ORDER_MARK));
        let line_starts = line_starts(&chars, start);
        Self {
            chars,
            line_starts,
            start,
        }
    }

    /// The offset where the line of `offset` starts.
    pub(super) fn line_start(&self, offset: usize) -> usize {
        self.line_starts[self.line_index(offset)]
    }

    pub(super) fn line(&self, offset: usize) -> usize {
        self.line_index(offset) + 1
    }

    pub(super) fn column(&self, offset: usize) -> usize {
        offset - self.line_start(offset) + 1
    }

    pub(super) fn span(&self, from: usize, to: usize) -> Span {
        Span::new(
            self.line(from),
            self.column(from),
            self.line(to),
            self.column(to),
            from,
            to,
        )
        .unwrap_or(Span::NOWHERE)
    }

    fn line_index(&self, offset: usize) -> usize {
        match self.line_starts.binary_search(&offset) {
            Ok(found) => found,
            Err(insert) => insert.saturating_sub(1),
        }
    }
}

fn line_starts(chars: &[char], first: usize) -> Vec<usize> {
    let mut starts = vec![first];
    let mut index = first;
    while index < chars.len() {
        let c = chars[index];
        let crlf = c == '\r' && chars.get(index + 1) == Some(&'\n');
        index += if crlf { 2 } else { 1 };
        if c == '\n' || c == '\r' {
            starts.push(index);
        }
    }
    starts
}
