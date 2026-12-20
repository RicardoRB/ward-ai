//! Builds the layout document of one Java source from its atoms. Blocks indent one level,
//! argument and parameter lists break one item per line, a statement ends its line, and
//! continuation lines are indented by the continuation levels. Only whitespace is decided here:
//! every token is written as it was.

use super::atoms::Atom;
use super::breaks::{self, Break};
use super::facts::Facts;
use super::frame::{Kind, Stack, indented};
use super::separator::Separator;
use super::spacing::Spacing;
use ward_analysis_engine::domain::format::Document;

const SPACE: &str = " ";

/// The brackets of the source do not balance.
pub(super) struct Unbalanced;

pub(super) struct Builder<'a> {
    atoms: &'a [Atom],
    facts: &'a Facts,
    max_blank_lines: usize,
    levels: usize,
    stack: Stack,
    separator: Separator<'a>,
    has_output: bool,
    previous: Option<usize>,
}

/// The kind of a text block token; a list that holds one breaks so its quotes start a line.
const TEXT_BLOCK_KIND: &str = "TEXT_BLOCK";

// Building the output.
impl<'a> Builder<'a> {
    pub(super) fn new(
        atoms: &'a [Atom],
        facts: &'a Facts,
        max_blank_lines: usize,
        levels: usize,
    ) -> Self {
        Self {
            atoms,
            facts,
            max_blank_lines,
            levels,
            stack: Stack::new(),
            separator: Separator::new(atoms, Spacing::new(atoms, facts)),
            has_output: false,
            previous: None,
        }
    }

    /// The document, ending in one line break.
    pub(super) fn build(mut self) -> Result<Document, Unbalanced> {
        for position in 0..self.atoms.len() {
            if self.atoms[position].is_comment() {
                self.emit_comment(position);
            } else {
                self.emit_code(position)?;
            }
            self.has_output = true;
            self.previous = Some(position);
            self.separator.remember(position);
        }
        if !self.stack.is_root_only() {
            return Err(Unbalanced);
        }
        if self.has_output {
            self.stack.root_add(Document::hard_line());
        }
        Ok(self.stack.into_root())
    }

    fn next_on_same_line(&self, position: usize) -> bool {
        self.atoms.get(position + 1).is_some_and(|next| next.newlines == 0)
    }

    fn emit_comment(&mut self, position: usize) {
        let atom = &self.atoms[position];
        if self.previous.is_some() && atom.newlines == 0 {
            // At the start of a list the comment opens the list's first line, where a space
            // before it would not survive a second run.
            let spaced = atom.gap_space && !self.stack.current_ref().starts_list();
            let text = if spaced { format!("{SPACE}{}", atom.text) } else { atom.text.clone() };
            self.stack.current().add(Document::text(text));
            let beside = !spaced && self.next_on_same_line(position);
            self.separator.end_comment(atom.is_line_comment(), beside);
            return;
        }
        // A block comment that opens a list with the first item beside it keeps the item there,
        // as it does when the comment follows the parenthesis on its line.
        let beside_item = !atom.is_line_comment()
            && self.stack.current_ref().starts_list()
            && self.next_on_same_line(position);
        self.flush(Break::Hard, position);
        self.stack.current().add(Document::text(atom.text.clone()));
        self.separator.end_comment(!beside_item, beside_item);
    }

    fn emit_code(&mut self, position: usize) -> Result<(), Unbalanced> {
        if breaks::is_close(&self.atoms[position].text) {
            self.close_frame(position)
        } else {
            self.emit_open_or_plain(position);
            Ok(())
        }
    }

    fn emit_open_or_plain(&mut self, position: usize) {
        let atom = &self.atoms[position];
        self.stack.end_case_labels(&atom.text);
        if self.starts_case_body(atom) {
            self.stack.pop_case();
            self.separator.set_pending(Break::Space);
        }
        let taken = self.separator.resolve(position, self.stack.block_top(), self.has_output);
        self.flush(taken, position);
        if breaks::is_open(&atom.text) {
            self.open_frame(position);
            return;
        }
        self.stack.current().add(Document::text(atom.text.clone()));
        if atom.kind == TEXT_BLOCK_KIND {
            self.stack.current().note_text_block();
        }
        let group_top = self.stack.current_ref().kind() == Kind::Group;
        let after =
            breaks::after_token(position, atom, self.facts, self.stack.block_top(), group_top);
        self.separator
            .end_code(after, false, self.facts.annotation_ends.contains(&position));
        if atom.text == breaks::COLON && self.facts.hard_after.contains(&position) {
            self.stack.push(Kind::Case, "");
        }
    }
}

// Frames and line breaks.
impl<'a> Builder<'a> {
    /// Whether a block opens right after a case colon, which keeps the brace on that line.
    fn starts_case_body(&self, atom: &Atom) -> bool {
        atom.text == breaks::OPEN_BLOCK
            && self.previous.is_some_and(|prev| self.facts.hard_after.contains(&prev))
            && self.stack.current_ref().kind() == Kind::Case
    }

    fn open_frame(&mut self, position: usize) {
        let atom = &self.atoms[position];
        let kind = breaks::open_kind(position, atom, self.facts);
        if kind == Kind::Block && !self.facts.expression_blocks.contains(&position) {
            self.stack.current().end_continuations();
        }
        self.stack.current().add(Document::text(atom.text.clone()));
        self.stack.push(kind, breaks::closing_of(&atom.text));
        let after = if kind == Kind::Block { Break::Hard } else { Break::None };
        self.separator.end_code(after, false, false);
    }

    fn close_frame(&mut self, position: usize) -> Result<(), Unbalanced> {
        let text = self.atoms[position].text.as_str();
        self.stack.end_cases();
        let hard = self.separator.take_pending() == Break::Hard;
        let frame = self.stack.pop().ok_or(Unbalanced)?;
        if !frame.has_close(text) {
            return Err(Unbalanced);
        }
        let kind = frame.kind();
        let levels = self.levels;
        let parent = self.stack.current();
        match kind {
            Kind::Block => frame.close_block(parent, text),
            Kind::Group => frame.close_group(parent, text, hard, levels),
            _ => frame.close_raw(parent, text, hard),
        }
        self.separator.end_code(
            Break::Unset,
            kind == Kind::Block,
            self.facts.annotation_ends.contains(&position),
        );
        Ok(())
    }

    /// Writes the break decided for the next token, or nothing before the first output.
    fn flush(&mut self, taken: Break, next: usize) {
        if !self.has_output {
            return;
        }
        let levels = self.levels;
        match taken {
            Break::Hard => self.hard_break(next),
            Break::Continue => {
                let kind = breaks::line_kind(&self.atoms[next].text);
                self.stack.current().continue_line(levels, kind);
            }
            Break::Line => {
                self.stack.current().end_continuations();
                self.stack.current().add(Document::line());
            }
            Break::List => self
                .stack
                .current()
                .add(indented(Document::group(Document::line()), levels)),
            Break::Space => self.stack.current().add(Document::text(SPACE)),
            Break::Unset | Break::None => {}
        }
    }

    /// Writes a line break that always happens. A comment inside a continued statement, and the
    /// code after it, stay on the statement's continuation; any other break ends the
    /// continuation. At the start of a list the list's own line break already precedes the first
    /// item, so nothing is added.
    fn hard_break(&mut self, next_index: usize) {
        let Some(prev_index) = self.previous else { return };
        let (previous, next) = (&self.atoms[prev_index], &self.atoms[next_index]);
        if self.stack.current_ref().starts_list() {
            return;
        }
        let inside_statement =
            previous.is_comment() || (next.is_comment() && !breaks::ends_statement(&previous.text));
        let levels = self.levels;
        let frame = self.stack.current();
        if (frame.continuation_active() && inside_statement)
            || breaks::continues_after_comment(previous, next)
        {
            frame.continue_line(levels, breaks::line_kind(&next.text));
            return;
        }
        frame.end_continuations();
        self.blank_lines(next, previous);
        self.stack.current().add(Document::hard_line());
    }

    fn blank_lines(&mut self, next: &Atom, previous: &Atom) {
        if previous.text == breaks::OPEN_BLOCK {
            return;
        }
        let kept = next.newlines.saturating_sub(1).min(self.max_blank_lines);
        for _ in 0..kept {
            self.stack.current().add(Document::text("\n"));
        }
    }
}
