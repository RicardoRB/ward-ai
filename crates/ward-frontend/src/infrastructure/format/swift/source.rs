//! The significant tokens of a Swift source and the text around them.

use crate::infrastructure::swift::lexer::{Channel, Token, lex};

/// A code or comment token.
pub(super) type Tk = Token;

/// The source as code points, with its significant tokens.
pub(super) struct Source {
    chars: Vec<char>,
    pub(super) tokens: Vec<Tk>,
}

impl Source {
    pub(super) fn new(text: &str) -> Self {
        let tokens = lex(text)
            .0
            .into_iter()
            .filter(|token| token.channel != Channel::Space)
            .collect();
        Self {
            chars: text.chars().collect(),
            tokens,
        }
    }

    /// The character at a code-point index, or NUL past the end.
    pub(super) fn char_at(&self, index: usize) -> char {
        self.chars.get(index).copied().unwrap_or('\0')
    }

    /// The text between two tokens.
    pub(super) fn between(&self, previous: &Tk, token: &Tk) -> String {
        self.slice(previous.stop + 1, token.start)
    }

    /// The text after the last token.
    pub(super) fn after(&self, last: &Tk) -> String {
        self.slice(last.stop + 1, self.chars.len())
    }

    fn slice(&self, from: usize, to: usize) -> String {
        if from >= to {
            String::new()
        } else {
            self.chars[from..to.min(self.chars.len())].iter().collect()
        }
    }
}

pub(super) fn count_newlines(text: &str) -> usize {
    text.matches('\n').count()
}
