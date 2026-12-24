//! The tokens of a file in source order, without comments, and the questions the project scans ask
//! of them: the text and kind at an index, keywords and punctuation.

use crate::domain::syntax::{leaf_text, leaves};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const DOT: &str = ".";
const OPEN_PAREN: &str = "(";
const IMPORT: &str = "import";
const EXPORT: &str = "export";
const REQUIRE: &str = "require";
/// The phases of a dynamic import.
const PHASES: [&str; 2] = ["defer", "source"];
const QUOTE: char = '\'';

/// The kind of an identifier token.
pub(crate) const IDENTIFIER: &str = "Identifier";
/// The kind of a string literal token.
pub(crate) const STRING: &str = "StringLiteral";

/// The tokens of one tree, read by index; an index out of range reads as an empty token.
pub(crate) struct Tokens<'t> {
    leaves: Vec<&'t SyntaxNode>,
}

impl<'t> Tokens<'t> {
    /// The tokens under `tree`.
    pub(crate) fn of(tree: &'t SyntaxNode) -> Self {
        Self {
            leaves: leaves(tree),
        }
    }

    /// How many tokens there are.
    pub(crate) fn len(&self) -> usize {
        self.leaves.len()
    }

    fn at(&self, i: isize) -> Option<&'t SyntaxNode> {
        usize::try_from(i)
            .ok()
            .and_then(|index| self.leaves.get(index).copied())
    }

    /// The text of token `i`, empty out of range.
    pub(crate) fn text(&self, i: isize) -> &'t str {
        self.at(i).map_or("", leaf_text)
    }

    /// The kind of token `i`, empty out of range.
    pub(crate) fn kind(&self, i: isize) -> &'t str {
        self.at(i).map_or("", |leaf| leaf.kind.as_str())
    }

    /// The span of token `i`, or nowhere out of range.
    pub(crate) fn span(&self, i: isize) -> Span {
        self.at(i).map_or(Span::NOWHERE, |leaf| leaf.span)
    }

    /// Whether token `i` is the word, and not a property after a dot.
    pub(crate) fn is_keyword(&self, i: isize, word: &str) -> bool {
        self.text(i) == word && self.text(i - 1) != DOT
    }

    /// Whether token `i` is the punctuation mark, which the grammar gives a quoted kind.
    pub(crate) fn is_punctuation(&self, i: isize, symbol: &str) -> bool {
        self.text(i) == symbol && self.kind(i).starts_with(QUOTE)
    }

    /// The index of the `(` of the call of `require` or `import` that token `i` starts, such as
    /// `import(`, `import.defer(` or `import.source(`.
    pub(crate) fn call_paren(&self, i: isize) -> Option<isize> {
        let import = self.is_keyword(i, IMPORT);
        let phased = import && self.text(i + 1) == DOT && PHASES.contains(&self.text(i + 2));
        let callee = if phased { i + 2 } else { i };
        let open = callee + 1;
        ((import || self.is_keyword(i, REQUIRE)) && self.text(open) == OPEN_PAREN).then_some(open)
    }

    /// Whether token `i` starts an import or export statement, not a call.
    pub(crate) fn is_statement_keyword(&self, i: isize) -> bool {
        self.is_keyword(i, EXPORT)
            || (self.is_keyword(i, IMPORT)
                && self.text(i + 1) != OPEN_PAREN
                && self.text(i + 1) != DOT)
    }
}

/// The text of a string literal without its quotes.
pub(crate) fn unquote(literal: &str) -> String {
    let chars: Vec<char> = literal.chars().collect();
    if chars.len() >= 2 {
        chars[1..chars.len() - 1].iter().collect()
    } else {
        literal.to_owned()
    }
}

/// A token index as the signed index the scans step back from.
pub(crate) fn signed(i: usize) -> isize {
    isize::try_from(i).unwrap_or(isize::MAX)
}
