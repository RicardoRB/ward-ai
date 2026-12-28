//! Places of a long text in bounded time: the conversions of `Span::byte_range` and
//! `Span::from_byte_range`, which count from the start of the text for each call.
use std::cell::{Cell, OnceCell};
use std::ops::Range;
use ward_analysis_api::domain::ir::Span;

/// The code points between two checkpoints.
const STRIDE: usize = 64;

/// The work a finder did, counted so that a test can tell how it grows with the file.
#[derive(Debug, Default)]
pub struct Steps(Cell<usize>);

impl Steps {
    pub(crate) fn add(&self, work: usize) {
        self.0.set(self.0.get() + work);
    }

    /// The work counted so far.
    #[must_use]
    pub fn count(&self) -> usize {
        self.0.get()
    }
}

/// Where the lines and every 64th code point of a text are.
#[derive(Debug)]
struct Index {
    /// The byte of the code points 0, 64, 128 and so on.
    marks: Vec<usize>,
    /// The code points of the text.
    points: usize,
    /// The byte where each line starts.
    lines: Vec<usize>,
}

/// Converts between the code points of spans and the bytes of one text. It reads the text once,
/// at the first conversion that needs to.
#[derive(Debug)]
pub struct Places<'t> {
    text: &'t str,
    ascii: OnceCell<bool>,
    index: OnceCell<Index>,
    steps: Steps,
}

impl<'t> Places<'t> {
    /// The places of `text`.
    #[must_use]
    pub fn new(text: &'t str) -> Self {
        Self { text, ascii: OnceCell::new(), index: OnceCell::new(), steps: Steps::default() }
    }

    /// The work done so far.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.steps.count()
    }

    fn ascii(&self) -> bool {
        *self.ascii.get_or_init(|| {
            self.steps.add(self.text.len());
            self.text.is_ascii()
        })
    }

    fn index(&self) -> &Index {
        self.index.get_or_init(|| {
            let mut index = Index { marks: Vec::new(), points: 0, lines: vec![0] };
            for (at, c) in self.text.char_indices() {
                if index.points.is_multiple_of(STRIDE) {
                    index.marks.push(at);
                }
                if c == '\n' {
                    index.lines.push(at + 1);
                }
                index.points += 1;
            }
            self.steps.add(index.points);
            index
        })
    }

    /// The byte of the code point at `offset`, or `None` when the text is shorter.
    fn byte_of(&self, offset: usize) -> Option<usize> {
        if self.ascii() {
            return (offset <= self.text.len()).then_some(offset);
        }
        let index = self.index();
        if offset >= index.points {
            return (offset == index.points).then_some(self.text.len());
        }
        let mark = index.marks[offset / STRIDE];
        self.steps.add(offset % STRIDE + 1);
        self.text[mark..].char_indices().nth(offset % STRIDE).map(|(at, _)| mark + at)
    }

    /// The code points before `byte`, which starts one or ends the text.
    fn points_before(&self, byte: usize) -> usize {
        if self.ascii() {
            return byte;
        }
        let index = self.index();
        let Some(mark) = index.marks.partition_point(|&mark| mark <= byte).checked_sub(1) else {
            return 0;
        };
        let since = self.text[index.marks[mark]..byte].chars().count();
        self.steps.add(since + 1);
        mark * STRIDE + since
    }

    /// The 1-based line and column, and the code point offset, of `byte`.
    fn position(&self, byte: usize) -> (usize, usize, usize) {
        let lines = &self.index().lines;
        let line = lines.partition_point(|&start| start <= byte);
        let offset = self.points_before(byte);
        let column = 1 + offset - self.points_before(lines[line - 1]);
        (line, column, offset)
    }

    /// The bytes `span` covers, like `Span::byte_range`.
    #[must_use]
    pub fn range(&self, span: &Span) -> Option<Range<usize>> {
        Some(self.byte_of(span.start_offset())?..self.byte_of(span.end_offset())?)
    }

    /// The span of a byte range, like `Span::from_byte_range`, and `None` where that one fails.
    #[must_use]
    pub fn span(&self, range: Range<usize>) -> Option<Span> {
        let valid = range.start <= range.end
            && self.text.is_char_boundary(range.start)
            && self.text.is_char_boundary(range.end);
        if !valid {
            return None;
        }
        let start = self.position(range.start);
        // The end position is that of the last code point of the range.
        let last = (range.start..range.end).rev().find(|&at| self.text.is_char_boundary(at));
        let end = last.map_or(start, |at| self.position(at));
        Span::new(start.0, start.1, end.0, end.1, start.2, self.points_before(range.end)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXTS: [&str; 9] = [
        "",
        "a",
        "\n",
        "ab\ncd\n",
        "a\r\nb\r\n",
        "é = 'añ'\n\nz",
        "𝔘x\n𝔘\n",
        "\n\né",
        "x\ry\n",
    ];

    fn assert_same(text: &str) {
        let places = Places::new(text);
        for start in 0..=text.len() + 2 {
            for end in 0..=text.len() + 2 {
                let expected = Span::from_byte_range(text, start..end).ok();
                assert_eq!(places.span(start..end), expected, "{text:?} {start}..{end}");
            }
        }
        let points = text.chars().count();
        for start in 0..=points + 2 {
            for end in start..=points + 2 {
                let span = Span::new(1, 1, 1, 1, start, end).expect("span");
                assert_eq!(places.range(&span), span.byte_range(text), "{text:?} {start}..{end}");
            }
        }
    }

    #[test]
    fn places_are_those_of_a_span() {
        for text in TEXTS {
            assert_same(text);
        }
    }

    #[test]
    fn places_of_a_line_longer_than_the_checkpoints_are_those_of_a_span() {
        assert_same(&format!("{}\n{}é", "abé𝔘".repeat(40), "y".repeat(70)));
        assert_same(&"é".repeat(128));
        assert_same(&"a".repeat(130));
    }
}
