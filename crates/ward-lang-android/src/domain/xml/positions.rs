//! Turns code point offsets of one text into 1-based lines and columns.
use ward_analysis_api::domain::ir::Span;

/// The line starts of a text; a line ends at `\n` or at a `\r` that no `\n` follows.
pub struct Positions {
    starts: Vec<usize>,
    length: usize,
}

impl Positions {
    pub fn new(text: &[char]) -> Self {
        let mut starts = vec![0];
        for (index, current) in text.iter().enumerate() {
            let next_is_newline = text.get(index + 1) == Some(&'\n');
            if *current == '\n' || *current == '\r' && !next_is_newline {
                starts.push(index + 1);
            }
        }
        Self {
            starts,
            length: text.len(),
        }
    }

    pub fn line(&self, offset: usize) -> usize {
        let offset = offset.min(self.length);
        self.starts.partition_point(|start| *start <= offset)
    }

    pub fn column(&self, offset: usize) -> usize {
        let offset = offset.min(self.length);
        offset - self.starts[self.line(offset) - 1] + 1
    }

    pub fn span(&self, start: usize, end: usize) -> Span {
        Span::new(
            self.line(start),
            self.column(start),
            self.line(end),
            self.column(end),
            start,
            end,
        )
        .unwrap_or(Span::NOWHERE)
    }
}
