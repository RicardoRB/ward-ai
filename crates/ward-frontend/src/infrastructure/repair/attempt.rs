//! One state of the parse text and its tree, and the edits that make the next one.

use super::{Applied, Edit, Failure, Grammar, ParseText, Repaired, overwrite};
use std::ops::{ControlFlow, Range};
use tree_sitter::{InputEdit, ParseOptions, ParseState, Parser, Point, Tree};

/// A parse text, the signs inserted in it, and the tree of both.
#[derive(Clone)]
pub(super) struct Attempt {
    /// As long as the source.
    pub(super) text: String,
    /// The insertions, at offsets of the source, in order.
    inserted: Vec<Edit>,
    /// The text the parser reads: `text` with the insertions.
    whole: String,
    /// The tree of `whole`, which the next parse starts from.
    parsed: Tree,
    /// `parsed` with the insertions deleted: the offsets of the source.
    pub(super) tree: Tree,
    /// Where `tree` fails, as the grammar says.
    pub(super) failure: Option<Failure>,
}

impl Attempt {
    /// The first parse of `text`.
    pub(super) fn of(text: String, tree: Tree) -> Self {
        let (whole, parsed) = (text.clone(), tree.clone());
        Self { text, inserted: Vec::new(), whole, parsed, tree, failure: None }
    }

    /// Reads where the tree fails, as the grammar says.
    pub(super) fn judge<G: Grammar>(&mut self, grammar: &G, parser: &mut Parser, tokens: &G::Tokens) {
        let parsed = ParseText { text: &self.text, whole: &self.whole, tree: &self.parsed, inserted: &self.inserted };
        self.failure = grammar.failure(parser, &self.tree, tokens, &parsed);
    }

    /// Whether the text already holds what `edit` would write.
    pub(super) fn holds(&self, edit: &Edit) -> bool {
        if edit.inserts() {
            return self.inserted.contains(edit);
        }
        self.text.get(edit.range.clone()) == Some(edit.replacement.as_str())
    }

    /// The text with `edits`, parsed from this tree; the failure is left to the caller.
    pub(super) fn with(&self, parser: &mut Parser, edits: &[Edit]) -> Option<Self> {
        let mut next = self.clone();
        let mut cursor = Cursor::default();
        for edit in ordered(edits) {
            // Two places can share an edit, and an insertion must not be written twice.
            if !next.holds(edit) {
                next.write(edit, &mut cursor);
            }
        }
        next.parse_from_edited(parser)?;
        Some(next)
    }

    /// The text with `edits` undone, `original` being the text before any repair; parsed from this
    /// tree, the failure left to the caller.
    pub(super) fn without(&self, parser: &mut Parser, edits: &[Edit], original: &str) -> Option<Self> {
        let mut next = self.clone();
        next.undo(edits, original);
        next.parse_from_edited(parser)?;
        Some(next)
    }

    /// Takes `edits` out of the texts and marks the tree as edited, without parsing.
    pub(super) fn undo(&mut self, edits: &[Edit], original: &str) {
        let mut cursor = Cursor::default();
        for edit in ordered(edits) {
            self.unwrite(edit, original, &mut cursor);
        }
    }

    /// The pieces `ranges` of the source, in order, with what was written and inserted in them,
    /// and the same text with `edits`, which stand in them, undone.
    pub(super) fn slice(&self, ranges: &[Range<usize>], edits: &[Edit], original: &str) -> Option<(String, String)> {
        let mut written = String::new();
        // For each piece, where it starts in `whole` and in `written`.
        let mut starts = Vec::new();
        for range in ranges {
            let start = self.in_whole(range.start) - self.inserted_at(range.start);
            starts.push((range.start, start, written.len()));
            written.push_str(self.whole.get(start..self.in_whole(range.end).max(start))?);
        }
        let mut undone = written.clone();
        for edit in ordered(edits).into_iter().rev() {
            let piece = starts.partition_point(|piece| piece.0 <= edit.range.start).checked_sub(1)?;
            let (_, in_whole, in_written) = starts[piece];
            let at = self.in_whole(edit.range.start).checked_sub(in_whole)? + in_written;
            let (bytes, old) = if edit.inserts() {
                let at = at.checked_sub(edit.replacement.len())?;
                (at..at + edit.replacement.len(), "")
            } else {
                (at..at + edit.range.len(), original.get(edit.range.clone())?)
            };
            undone.get(bytes.clone())?;
            undone.replace_range(bytes, old);
        }
        Some((written, undone))
    }

    /// The bytes that are inserted before the byte `at` of the source.
    fn inserted_at(&self, at: usize) -> usize {
        self.inserted.iter().filter(|i| i.range.start == at).map(|i| i.replacement.len()).sum()
    }

    /// Whether the last parse had no error at all, tolerated ones included.
    pub(super) fn has_no_error(&self) -> bool {
        !self.tree.root_node().has_error()
    }

    /// Parses the edited text, stopping at the first error; the tree is taken only when it has
    /// none.
    pub(super) fn parse_clean(&mut self, parser: &mut Parser) -> bool {
        let bytes = self.whole.as_bytes();
        let mut read = |at: usize, _: Point| bytes.get(at..).unwrap_or_default();
        let mut progress = |state: &ParseState| {
            if state.has_error() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        };
        let options = ParseOptions::new().progress_callback(&mut progress);
        let tree = parser.parse_with_options(&mut read, Some(&self.parsed), Some(options));
        if tree.is_none() {
            // The next parse must not resume the one that was stopped.
            parser.reset();
        }
        let Some(tree) = tree.filter(|tree| !tree.root_node().has_error()) else {
            return false;
        };
        self.parsed = tree;
        true
    }

    /// Parses the edited text from the tree of the last one.
    pub(super) fn parse_from_edited(&mut self, parser: &mut Parser) -> Option<()> {
        self.parsed = parser.parse(&self.whole, Some(&self.parsed))?;
        self.tree = self.without_insertions();
        Some(())
    }

    /// The same text parsed from nothing, as a parse of an edited tree can differ around errors.
    pub(super) fn reparsed(mut self, parser: &mut Parser) -> Option<Self> {
        self.parsed = parser.parse(&self.whole, None)?;
        self.tree = self.without_insertions();
        Some(self)
    }

    pub(super) fn into_repaired(self, applied: Vec<Applied>) -> Repaired {
        Repaired { tree: self.tree, text: self.text, applied, failure: self.failure }
    }

    /// Writes `edit`.
    fn write(&mut self, edit: &Edit, cursor: &mut Cursor) {
        let start = self.in_whole(edit.range.start);
        if edit.inserts() {
            let after = self.inserted.partition_point(|i| i.range.start <= edit.range.start);
            self.inserted.insert(after, edit.clone());
        } else {
            overwrite(&mut self.text, edit);
        }
        self.splice(start..start + edit.range.len(), &edit.replacement, cursor);
    }

    /// Takes back `edit`, which was written.
    fn unwrite(&mut self, edit: &Edit, original: &str, cursor: &mut Cursor) {
        if edit.inserts() {
            let Some(index) = self.inserted.iter().position(|i| i == edit) else {
                return;
            };
            let added: usize = self.inserted[..index].iter().map(|i| i.replacement.len()).sum();
            let start = edit.range.start + added;
            self.inserted.remove(index);
            self.splice(start..start + edit.replacement.len(), "", cursor);
            return;
        }
        let Some(old) = original.get(edit.range.clone()) else {
            return;
        };
        overwrite(&mut self.text, &Edit { range: edit.range.clone(), replacement: old.to_owned() });
        let start = self.in_whole(edit.range.start);
        self.splice(start..start + edit.range.len(), old, cursor);
    }

    /// Puts `new` where `range` of `whole` stands, and tells the tree.
    fn splice(&mut self, range: Range<usize>, new: &str, cursor: &mut Cursor) {
        let start_position = cursor.to(&self.whole, range.start);
        let old_end_position = { *cursor }.to(&self.whole, range.end);
        self.whole.replace_range(range.clone(), new);
        let new_end = range.start + new.len();
        self.parsed.edit(&InputEdit {
            start_byte: range.start,
            old_end_byte: range.end,
            new_end_byte: new_end,
            start_position,
            old_end_position,
            new_end_position: { *cursor }.to(&self.whole, new_end),
        });
    }

    /// The offset in `whole` of an offset of the source, after what was inserted there.
    fn in_whole(&self, at: usize) -> usize {
        let before = self.inserted.iter().take_while(|i| i.range.start <= at);
        at + before.map(|i| i.replacement.len()).sum::<usize>()
    }

    /// `parsed` edited as if each insertion were deleted: it stays as an empty node, and every
    /// other node has its offsets in the source.
    fn without_insertions(&self) -> Tree {
        let mut tree = self.parsed.clone();
        let mut cursor = Cursor::default();
        for insertion in &self.inserted {
            let start = insertion.range.start;
            let end = start + insertion.replacement.len();
            // The insertions before this one are deleted again, so `start` is its place.
            let start_position = cursor.to(&self.text, start);
            tree.edit(&InputEdit {
                start_byte: start,
                old_end_byte: end,
                new_end_byte: start,
                start_position,
                old_end_position: Point::new(start_position.row, start_position.column + end - start),
                new_end_position: start_position,
            });
        }
        tree
    }
}

/// The edits in the order of the text.
fn ordered(edits: &[Edit]) -> Vec<&Edit> {
    let mut ordered: Vec<&Edit> = edits.iter().collect();
    ordered.sort_by_key(|edit| edit.range.start);
    ordered
}

/// A place of a text that moves forward, so that the rows and columns of many places cost one
/// read of the text.
#[derive(Clone, Copy, Default)]
struct Cursor {
    at: usize,
    row: usize,
    line_start: usize,
}

impl Cursor {
    /// The row and byte column of the byte `at` of `text`. A place before the last one asked for
    /// is read from the start.
    fn to(&mut self, text: &str, at: usize) -> Point {
        if at < self.at {
            *self = Self::default();
        }
        let passed = &text.as_bytes()[self.at..at];
        if let Some(newline) = passed.iter().rposition(|&b| b == b'\n') {
            self.row += passed.iter().filter(|&&b| b == b'\n').count();
            self.line_start = self.at + newline + 1;
        }
        self.at = at;
        Point::new(self.row, at - self.line_start)
    }
}
