//! Reads the tokens of a tree by position, as `NodeTokens`: a position past either end reads as
//! empty text.

use crate::domain::syntax::{leaf_text, leaves};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The tokens of a tree, in source order, without comments.
pub(super) struct Tokens<'t> {
    leaves: Vec<&'t SyntaxNode>,
}

impl<'t> Tokens<'t> {
    /// The tokens under `root`.
    pub(super) fn of(root: &'t SyntaxNode) -> Self {
        Self {
            leaves: leaves(root),
        }
    }

    pub(super) fn size(&self) -> isize {
        isize::try_from(self.leaves.len()).unwrap_or(isize::MAX)
    }

    fn at(&self, index: isize) -> Option<&'t SyntaxNode> {
        usize::try_from(index)
            .ok()
            .and_then(|at| self.leaves.get(at).copied())
    }

    /// The token at `index`, which must be a position of the tokens.
    pub(super) fn leaf(&self, index: isize) -> Option<&'t SyntaxNode> {
        self.at(index)
    }

    pub(super) fn text(&self, index: isize) -> &'t str {
        self.at(index).map_or("", leaf_text)
    }

    pub(super) fn kind(&self, index: isize) -> &'t str {
        self.at(index).map_or("", |leaf| leaf.kind.as_str())
    }
}

/// Testing a token.
impl<'t> Tokens<'t> {
    /// The text that each `*` of `words` matched from `start`, when every other word matches.
    pub(super) fn matches(&self, start: isize, words: &[&str]) -> Option<Vec<&'t str>> {
        let mut captured = Vec::new();
        for (offset, word) in (0_isize..).zip(words) {
            let token = self.text(start + offset);
            if *word == "*" {
                captured.push(token);
            } else if *word != token {
                return None;
            }
        }
        Some(captured)
    }

    /// Whether `words` match from `start`.
    pub(super) fn is(&self, start: isize, words: &[&str]) -> bool {
        self.matches(start, words).is_some()
    }

    /// The index of the brace that closes the one at `open`, or -1.
    pub(super) fn closing(&self, open: isize) -> isize {
        let mut depth = 0;
        let mut index = open.max(0);
        while index < self.size() {
            if self.is_punctuation(index, "{") {
                depth += 1;
            } else if self.is_punctuation(index, "}") {
                depth -= 1;
                if depth == 0 {
                    return index;
                }
            }
            index += 1;
        }
        -1
    }

    /// Whether token `index` is the word and not a property after a dot.
    pub(super) fn is_keyword(&self, index: isize, word: &str) -> bool {
        self.text(index) == word && self.text(index - 1) != "."
    }

    /// Whether token `index` is the punctuation mark, which the grammar gives a quoted kind.
    pub(super) fn is_punctuation(&self, index: isize, symbol: &str) -> bool {
        self.text(index) == symbol && self.kind(index).starts_with('\'')
    }
}
