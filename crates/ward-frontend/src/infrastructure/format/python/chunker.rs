//! Turns the entries of a source into chunks: blank runs capped by the blank line option, own-line
//! comments and logical lines. Indentation comes from the lexer's INDENT and DEDENT entries, so the
//! nesting of the source never changes; an own-line comment takes the level of the block whose
//! column it is at.

use super::chunk::Chunk;
use super::entries::{Entry, Kind};
use super::java_text::is_blank;
use super::line::Line;

const ROOT_COLUMNS: usize = 1;

/// An own-line comment whose level waits for the next line of code.
struct Pending {
    index: usize,
    column: usize,
}

/// Chunks one source text.
pub(super) struct Chunker<'a> {
    units: &'a [u16],
    lines: Vec<&'a str>,
    indent_unit: &'a str,
    max_blank: usize,
    chunks: Vec<Chunk>,
    columns: Vec<usize>,
    pending: Vec<Pending>,
    line: Option<Line<'a>>,
    indent_pending: bool,
    last_end: usize,
}

impl<'a> Chunker<'a> {
    /// A chunker for a source text with `\n` line endings: `units` are its UTF-16 units, `indent_unit`
    /// is the text of one level and `max_blank` the most blank lines kept in a row.
    pub(super) fn new(
        source: &'a str,
        units: &'a [u16],
        indent_unit: &'a str,
        max_blank: usize,
    ) -> Self {
        Self {
            units,
            lines: source.split('\n').collect(),
            indent_unit,
            max_blank,
            chunks: Vec::new(),
            columns: vec![0],
            pending: Vec::new(),
            line: None,
            indent_pending: false,
            last_end: 0,
        }
    }

    /// Chunks the entries, which are in source order.
    pub(super) fn run(mut self, entries: &[Entry]) -> Vec<Chunk> {
        for entry in entries {
            self.dispatch(entry);
        }
        self.finish_line();
        self.resolve_pending();
        self.chunks
    }

    fn dispatch(&mut self, entry: &Entry) {
        match entry.kind {
            Kind::Newline => self.finish_line(),
            Kind::Indent => self.indent_pending = true,
            Kind::Dedent => {
                if self.columns.len() > ROOT_COLUMNS {
                    self.columns.pop();
                }
            }
            Kind::Comment => self.comment(entry),
            Kind::Token => self.token(entry),
        }
    }

    fn comment(&mut self, entry: &Entry) {
        let inside = self
            .line
            .as_ref()
            .is_some_and(|line| !entry.own_line || line.inside_brackets());
        if let (true, Some(line)) = (inside, self.line.as_mut()) {
            line.add_comment(entry);
        } else {
            self.finish_line();
            self.add_blank(entry.line);
            self.pending.push(Pending {
                index: self.chunks.len(),
                column: entry.column,
            });
            self.chunks.push(Chunk::Comment(entry.text.clone()));
        }
        self.last_end = entry.line;
    }

    /// Gives the own-line comments waiting for their block the level of their column.
    fn resolve_pending(&mut self) {
        for waiting in std::mem::take(&mut self.pending) {
            let depth = self.depth_of(waiting.column);
            if let Some(Chunk::Comment(text)) = self.chunks.get(waiting.index) {
                let indented = format!("{}{text}", self.indent_unit.repeat(depth));
                self.chunks[waiting.index] = Chunk::Comment(indented);
            }
        }
    }

    fn token(&mut self, entry: &Entry) {
        if self.line.is_none() {
            self.start_line(entry);
        }
        if let Some(line) = self.line.as_mut() {
            line.add_token(entry);
        }
        self.last_end = entry.end_line();
    }

    fn start_line(&mut self, entry: &Entry) {
        self.add_blank(entry.line);
        if self.indent_pending {
            self.columns.push(entry.column);
            self.indent_pending = false;
        }
        self.resolve_pending();
        self.line = Some(Line::new(
            self.units,
            self.columns.len() - 1,
            self.indent_unit,
        ));
    }

    fn finish_line(&mut self) {
        if let Some(line) = self.line.take() {
            self.chunks.push(line.into_chunk());
        }
    }

    fn add_blank(&mut self, line_number: usize) {
        if self.chunks.is_empty() {
            return;
        }
        let kept = self
            .blank_between(self.last_end, line_number)
            .min(self.max_blank);
        if kept > 0 {
            self.chunks.push(Chunk::Blank(kept));
        }
    }

    /// Counts the blank lines strictly between two lines.
    fn blank_between(&self, from: usize, to: usize) -> usize {
        (from + 1..to)
            .filter(|number| {
                self.lines
                    .get(number - 1)
                    .is_some_and(|line| is_blank(line))
            })
            .count()
    }

    /// The level of the innermost block whose column is at or before the given column.
    fn depth_of(&self, column: usize) -> usize {
        self.columns
            .iter()
            .rposition(|start| *start <= column)
            .unwrap_or(0)
    }
}
