//! A parse text and the tree the parser read from it, kept in step as edits are written and taken
//! back.

use super::cursor::Cursor;
use super::insertions::Insertions;
use super::{Edit, ParseText, overwrite};
use std::ops::Range;
use tree_sitter::{InputEdit, Tree};

/// A parse text, the signs inserted in it, and the tree of both.
#[derive(Clone)]
pub(super) struct EditedText {
    /// As long as the source.
    pub(super) text: String,
    pub(super) insertions: Insertions,
    /// The text the parser reads: `text` with the insertions.
    pub(super) whole: String,
    /// The tree of `whole`, which the next parse starts from.
    pub(super) parsed: Tree,
}

impl EditedText {
    /// `text` with no edit, and its tree.
    pub(super) fn of(text: String, parsed: Tree) -> Self {
        let whole = text.clone();
        Self { text, insertions: Insertions::default(), whole, parsed }
    }

    /// The texts of the tree, as a grammar reads them.
    pub(super) fn parse_text(&self) -> ParseText<'_> {
        ParseText { text: &self.text, whole: &self.whole, tree: &self.parsed, inserted: self.insertions.as_slice() }
    }

    /// Whether the text already holds what `edit` would write.
    pub(super) fn holds(&self, edit: &Edit) -> bool {
        if edit.inserts() {
            return self.insertions.contains(edit);
        }
        self.text.get(edit.range.clone()) == Some(edit.replacement.as_str())
    }

    /// Writes `edits` into the texts and marks the tree as edited.
    pub(super) fn apply(&mut self, edits: &[Edit]) {
        let mut cursor = Cursor::default();
        for edit in ordered(edits) {
            // Two places can share an edit, and an insertion must not be written twice.
            if !self.holds(edit) {
                self.write(edit, &mut cursor);
            }
        }
    }

    /// Takes `edits` out of the texts and marks the tree as edited, without parsing. `original` is
    /// the text before any repair.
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
            let start = self.insertions.in_whole(range.start) - self.insertions.length_at(range.start);
            starts.push((range.start, start, written.len()));
            written.push_str(self.whole.get(start..self.insertions.in_whole(range.end).max(start))?);
        }
        let mut undone = written.clone();
        for edit in ordered(edits).into_iter().rev() {
            let piece = starts.partition_point(|piece| piece.0 <= edit.range.start).checked_sub(1)?;
            let (_, in_whole, in_written) = starts[piece];
            let at = self.insertions.in_whole(edit.range.start).checked_sub(in_whole)? + in_written;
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

    /// Writes `edit`.
    fn write(&mut self, edit: &Edit, cursor: &mut Cursor) {
        let start = self.insertions.in_whole(edit.range.start);
        if edit.inserts() {
            self.insertions.add(edit);
        } else {
            overwrite(&mut self.text, edit);
        }
        self.splice(&(start..start + edit.range.len()), &edit.replacement, cursor);
    }

    /// Takes back `edit`, which was written.
    fn unwrite(&mut self, edit: &Edit, original: &str, cursor: &mut Cursor) {
        if edit.inserts() {
            let Some(start) = self.insertions.take(edit) else {
                return;
            };
            self.splice(&(start..start + edit.replacement.len()), "", cursor);
            return;
        }
        let Some(old) = original.get(edit.range.clone()) else {
            return;
        };
        overwrite(&mut self.text, &Edit { range: edit.range.clone(), replacement: old.to_owned() });
        let start = self.insertions.in_whole(edit.range.start);
        self.splice(&(start..start + edit.range.len()), old, cursor);
    }

    /// Puts `new` where `range` of `whole` stands, and tells the tree.
    fn splice(&mut self, range: &Range<usize>, new: &str, cursor: &mut Cursor) {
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
}

/// The edits in the order of the text.
fn ordered(edits: &[Edit]) -> Vec<&Edit> {
    let mut ordered: Vec<&Edit> = edits.iter().collect();
    ordered.sort_by_key(|edit| edit.range.start);
    ordered
}
