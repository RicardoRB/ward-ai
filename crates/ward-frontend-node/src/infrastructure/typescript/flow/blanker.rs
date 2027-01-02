//! The output text of the stripper, as `FlowBlanker` keeps it: blanks token ranges, keeps every
//! line break, and remembers which tokens are gone. It works on UTF-16 units, as Java does, so a
//! blanked character becomes one space per unit.

use super::tokens::Tokens;

pub(super) struct Blanker {
    out: Vec<u16>,
    skipped: Vec<bool>,
}

fn is_line_break(unit: u16) -> bool {
    matches!(unit, 0x0a | 0x0d | 0x2028 | 0x2029)
}

const SPACE: u16 = 0x20;
const TAB: u16 = 0x09;

impl Blanker {
    pub(super) fn new(text: &str, tokens: &Tokens) -> Self {
        Self {
            out: text.encode_utf16().collect(),
            skipped: vec![false; usize::try_from(tokens.size()).unwrap_or(0)],
        }
    }

    /// The text with everything blanked so far.
    pub(super) fn result(&self) -> String {
        String::from_utf16_lossy(&self.out)
    }

    /// Writes `replacement` over the units that start at `start`.
    pub(super) fn overwrite(&mut self, start: usize, replacement: &str) {
        for (i, unit) in replacement.encode_utf16().enumerate() {
            if let Some(slot) = self.out.get_mut(start + i) {
                *slot = unit;
            }
        }
    }

    /// Tells whether the unit at `offset` is a space or a tab, so it can be replaced.
    pub(super) fn is_blank(&self, offset: Option<usize>) -> bool {
        offset
            .and_then(|o| self.out.get(o))
            .is_some_and(|&u| u == SPACE || u == TAB)
    }

    /// The index of the closest token before `at` that was not blanked, or -1.
    pub(super) fn previous(&self, at: isize) -> isize {
        let mut index = at - 1;
        while index >= 0 && self.is_skipped(index) {
            index -= 1;
        }
        index
    }

    fn is_skipped(&self, index: isize) -> bool {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.skipped.get(i))
            .copied()
            .unwrap_or(false)
    }

    /// Blanks the tokens `[from, to)` and keeps every line break.
    pub(super) fn blank(&mut self, tokens: &Tokens, from: isize, to: isize) {
        if to <= from {
            return;
        }
        let start = tokens.at(from).start.min(self.out.len());
        let stop = tokens.at(to - 1).stop.min(self.out.len());
        for unit in self.out.iter_mut().take(stop).skip(start) {
            if !is_line_break(*unit) {
                *unit = SPACE;
            }
        }
        for i in from.max(0)..to {
            match usize::try_from(i)
                .ok()
                .and_then(|i| self.skipped.get_mut(i))
            {
                Some(slot) => *slot = true,
                None => break,
            }
        }
    }

    /// Blanks the tokens `[from, end)` and returns `end`.
    pub(super) fn blank_through(&mut self, tokens: &Tokens, from: isize, end: isize) -> isize {
        self.blank(tokens, from, end);
        end
    }
}
