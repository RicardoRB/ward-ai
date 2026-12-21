//! How much of the compared code is covered by copies. A token counts once, however many clones
//! contain it.

use super::detector::Clone;
use super::tokens::{FileTokens, Token, compact};
use std::collections::BTreeMap;

const PERCENT: u64 = 100;

/// The tokens inside at least one copy, over all tokens of the files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DuplicatedShare {
    duplicated: u64,
    total: u64,
}

impl DuplicatedShare {
    /// Measures `clones`, found among `files`, against the tokens of those files.
    #[must_use]
    pub fn of(files: &BTreeMap<String, Vec<Token>>, clones: &[Clone]) -> Self {
        Self::of_files(&compact(files), clones)
    }

    /// Like [`Self::of`], over the tokens of each file as ids.
    #[must_use]
    pub fn of_files(files: &BTreeMap<String, FileTokens>, clones: &[Clone]) -> Self {
        let mut duplicated = 0;
        let mut total = 0;
        for (path, tokens) in files {
            let copies: Vec<(usize, usize)> = clones
                .iter()
                .flat_map(|clone| clone.copies.iter())
                .filter(|copy| &copy.path == path)
                .map(|copy| (copy.span.start_offset(), copy.span.end_offset()))
                .collect();
            total += tokens.len() as u64;
            duplicated += tokens
                .spans
                .iter()
                .filter(|span| {
                    let start = span.start_offset();
                    copies.iter().any(|(from, to)| start >= *from && start < *to)
                })
                .count() as u64;
        }
        Self { duplicated, total }
    }

    /// The tokens inside at least one copy.
    #[must_use]
    pub const fn duplicated_tokens(&self) -> u64 {
        self.duplicated
    }

    /// The tokens of all compared files.
    #[must_use]
    pub const fn total_tokens(&self) -> u64 {
        self.total
    }

    /// The share as a percentage, rounded down; zero when there are no tokens.
    #[must_use]
    pub fn percent(&self) -> u64 {
        (self.duplicated * PERCENT).checked_div(self.total).unwrap_or(0)
    }

    /// Whether the share is strictly above `max_percent`, compared without rounding.
    #[must_use]
    pub const fn exceeds(&self, max_percent: usize) -> bool {
        self.duplicated * PERCENT > max_percent as u64 * self.total
    }
}
