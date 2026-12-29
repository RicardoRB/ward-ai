//! The signs inserted in a parse text, for which the source has no room, and the offsets they
//! move.

use super::Edit;
use super::cursor::Cursor;
use tree_sitter::{InputEdit, Point, Tree};

/// The insertions, at offsets of the source, in order.
#[derive(Clone, Default)]
pub(super) struct Insertions(Vec<Edit>);

impl Insertions {
    pub(super) fn as_slice(&self) -> &[Edit] {
        &self.0
    }

    /// Whether `edit` is one of them.
    pub(super) fn contains(&self, edit: &Edit) -> bool {
        self.0.contains(edit)
    }

    /// Records `edit` after those at its byte.
    pub(super) fn add(&mut self, edit: &Edit) {
        let after = self.0.partition_point(|i| i.range.start <= edit.range.start);
        self.0.insert(after, edit.clone());
    }

    /// Forgets `edit`; the offset in the whole text where its bytes start, none when it is not one
    /// of them.
    pub(super) fn take(&mut self, edit: &Edit) -> Option<usize> {
        let index = self.0.iter().position(|i| i == edit)?;
        let added: usize = self.0[..index].iter().map(|i| i.replacement.len()).sum();
        self.0.remove(index);
        Some(edit.range.start + added)
    }

    /// The offset in the whole text of an offset of the source, after what was inserted there.
    pub(super) fn in_whole(&self, at: usize) -> usize {
        let before = self.0.iter().take_while(|i| i.range.start <= at);
        at + before.map(|i| i.replacement.len()).sum::<usize>()
    }

    /// The bytes that are inserted before the byte `at` of the source.
    pub(super) fn length_at(&self, at: usize) -> usize {
        self.0.iter().filter(|i| i.range.start == at).map(|i| i.replacement.len()).sum()
    }

    /// `parsed`, the tree of `text` with the insertions, edited as if each insertion were deleted:
    /// it stays as an empty node, and every other node has its offsets in the source.
    pub(super) fn deleted_from(&self, parsed: &Tree, text: &str) -> Tree {
        let mut tree = parsed.clone();
        let mut cursor = Cursor::default();
        for insertion in &self.0 {
            let start = insertion.range.start;
            let end = start + insertion.replacement.len();
            // The insertions before this one are deleted again, so `start` is its place.
            let start_position = cursor.to(text, start);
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
