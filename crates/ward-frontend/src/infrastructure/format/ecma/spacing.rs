//! The spacing between two tokens on one line. A space is only ever added or removed where the two
//! tokens cannot merge, so the text of each token stays exactly as written.

use super::text;
use super::token::EcmaToken;
use ward_analysis_engine::domain::format::Document;

const SPACE: &str = " ";
const NO_SPACE_AFTER: [&str; 4] = ["(", "[", ".", "?."];
const NO_SPACE_BEFORE: [&str; 6] = [")", "]", ",", ";", ".", "?."];
const SPACED_OPERATORS: [&str; 13] = [
    "=", "=>", "==", "===", "!=", "!==", "+=", "-=", "*=", "/=", "&&", "||", "??",
];
const ALWAYS_SPACED: [&str; 4] = [",", ";", ":", "{"];
const ARITHMETIC: [&str; 5] = ["+", "-", "*", "/", "%"];
const KEYWORDS_BEFORE_PARENTHESIS: [&str; 12] = [
    "if", "for", "while", "switch", "return", "typeof", "void", "delete", "await", "yield",
    "throw", "case",
];

/// The spacing rules over the tokens of one source.
pub(super) struct Spacing<'a> {
    tokens: &'a [EcmaToken],
}

impl<'a> Spacing<'a> {
    /// Binds the spacing rules to the tokens of one source.
    pub(super) const fn new(tokens: &'a [EcmaToken]) -> Self {
        Self { tokens }
    }

    /// The space between two adjacent tokens on the same line, or none.
    pub(super) fn between(&self, prev: usize, next: usize) -> Document {
        let before = self.text(prev);
        let after = self.text(next);
        if NO_SPACE_AFTER.contains(&before)
            || NO_SPACE_BEFORE.contains(&after)
            || self.is_optional_sign(prev)
            || self.is_optional_sign(next)
        {
            return Document::text("");
        }
        if is_spaced(before, after)
            || self.is_binary_at(prev, next)
            || self.is_keyword_call(prev, next)
        {
            return Document::text(SPACE);
        }
        Document::text(if self.tokens[next].space_before {
            SPACE
        } else {
            ""
        })
    }

    /// The sign of the `-?` or `+?` of a mapped type, which touches the bracket and the mark.
    fn is_optional_sign(&self, index: usize) -> bool {
        matches!(self.text(index), "+" | "-") && self.tokens.get(index + 1).is_some_and(|mark| mark.text == "?")
    }

    /// An arithmetic sign is binary, with a space on each side, when an operand comes before it.
    fn is_binary_at(&self, prev: usize, next: usize) -> bool {
        (ARITHMETIC.contains(&self.text(next)) && text::is_operand(self.text(prev)))
            || (prev >= 1
                && ARITHMETIC.contains(&self.text(prev))
                && text::is_operand(self.text(prev - 1)))
    }

    /// A keyword such as `if` or `return` takes a space before its parenthesis.
    fn is_keyword_call(&self, prev: usize, next: usize) -> bool {
        let after = self.text(next);
        let member = prev >= 1 && matches!(self.text(prev - 1), "." | "?.");
        KEYWORDS_BEFORE_PARENTHESIS.contains(&self.text(prev))
            && (after == "(" || after == "[")
            && !member
    }

    fn text(&self, index: usize) -> &'a str {
        &self.tokens[index].text
    }
}

fn is_spaced(before: &str, after: &str) -> bool {
    ALWAYS_SPACED.contains(&before)
        || after == "{"
        || before == "}"
        || after == "}"
        || SPACED_OPERATORS.contains(&before)
        || SPACED_OPERATORS.contains(&after)
}
