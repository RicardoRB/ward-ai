//! Holds the break the previous token left and decides the break before the next token: the
//! explicit rule of the previous token first, then the next token's own rule, then the source
//! whitespace.

use super::atoms::Atom;
use super::breaks::{self, Break};
use super::spacing::Spacing;

pub(super) struct Separator<'a> {
    atoms: &'a [Atom],
    spacing: Spacing<'a>,
    pending: Break,
    after_block_close: bool,
    after_annotation: bool,
    previous: Option<usize>,
}

impl<'a> Separator<'a> {
    pub(super) fn new(atoms: &'a [Atom], spacing: Spacing<'a>) -> Self {
        Self {
            atoms,
            spacing,
            pending: Break::Unset,
            after_block_close: false,
            after_annotation: false,
            previous: None,
        }
    }

    /// Remembers the atom just written, so the next token's spacing can look back at it.
    pub(super) fn remember(&mut self, index: usize) {
        self.previous = Some(index);
    }

    /// The break before a code token.
    pub(super) fn resolve(&self, index: usize, block_top: bool, has_output: bool) -> Break {
        let explicit = self.explicit_break(&self.atoms[index], block_top);
        if explicit == Break::Unset { self.gap_break(index, has_output) } else { explicit }
    }

    /// The pending break, cleared.
    pub(super) fn take_pending(&mut self) -> Break {
        std::mem::replace(&mut self.pending, Break::Unset)
    }

    /// Records what a code token leaves for the next one.
    pub(super) fn end_code(&mut self, next: Break, block_closed: bool, annotation_end: bool) {
        self.pending = next;
        self.after_block_close = block_closed;
        self.after_annotation = annotation_end;
    }

    /// Records a comment. A line comment always leaves a break after it.
    pub(super) fn end_comment(&mut self, line_comment: bool, space_after: bool) {
        self.after_block_close = false;
        self.after_annotation = false;
        if line_comment {
            self.pending = Break::Hard;
        } else if space_after {
            self.pending = Break::Space;
        }
    }

    pub(super) fn set_pending(&mut self, next: Break) {
        self.pending = next;
    }

    fn explicit_break(&self, atom: &Atom, block_top: bool) -> Break {
        if self.after_block_close {
            return breaks::after_block(&atom.text);
        }
        if self.after_annotation {
            return if atom.newlines > 0 && block_top { Break::Hard } else { Break::Space };
        }
        match self.pending {
            Break::Hard | Break::Line | Break::List | Break::None => self.pending,
            _ => Break::Unset,
        }
    }

    fn gap_break(&self, index: usize, has_output: bool) -> Break {
        let atom = &self.atoms[index];
        let before = breaks::before_of(atom);
        if before != Break::Unset {
            return before;
        }
        if self.pending == Break::Space {
            return Break::Space;
        }
        if atom.newlines > 0 && has_output {
            return Break::Continue;
        }
        match self.previous {
            Some(prev) if self.spacing.space_between((prev, &self.atoms[prev]), (index, atom)) => {
                Break::Space
            }
            _ => Break::None,
        }
    }
}
