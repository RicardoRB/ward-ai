//! One state of the parse text and its tree, and the edits that make the next one.

use super::{Applied, Edit, Failure, Repaired, overwrite};
use tree_sitter::{InputEdit, Parser, Point, Tree};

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
        for edit in edits {
            next.write(edit);
        }
        next.parsed = parser.parse(&next.whole, Some(&next.parsed))?;
        next.tree = next.without_insertions();
        Some(next)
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

    fn write(&mut self, edit: &Edit) {
        let start = self.in_whole(edit.range.start);
        let old_end = start + edit.range.len();
        let old_end_position = point(&self.whole, old_end);
        if edit.inserts() {
            self.whole.insert_str(start, &edit.replacement);
            let after = self.inserted.partition_point(|i| i.range.start <= edit.range.start);
            self.inserted.insert(after, edit.clone());
        } else {
            overwrite(&mut self.whole, &Edit { range: start..old_end, replacement: edit.replacement.clone() });
            overwrite(&mut self.text, edit);
        }
        let new_end = start + edit.replacement.len();
        self.parsed.edit(&InputEdit {
            start_byte: start,
            old_end_byte: old_end,
            new_end_byte: new_end,
            start_position: point(&self.whole, start),
            old_end_position,
            new_end_position: point(&self.whole, new_end),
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
        for insertion in &self.inserted {
            let start = insertion.range.start;
            let end = start + insertion.replacement.len();
            let start_position = point(&self.text, start);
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

/// The row and byte column of a byte of `text`.
fn point(text: &str, at: usize) -> Point {
    let before = &text.as_bytes()[..at];
    let line = before.iter().rposition(|&b| b == b'\n').map_or(0, |n| n + 1);
    Point::new(before.iter().filter(|&&b| b == b'\n').count(), at - line)
}
