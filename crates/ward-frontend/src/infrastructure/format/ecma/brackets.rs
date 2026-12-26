//! Finds, once per source, which brace opens a block, which bracket closes which opener, and which
//! bracket lists may break as a group.

use super::text;
use super::token::EcmaToken;

const COLON: &str = ":";
const COMMA: &str = ",";
const SEMICOLON: &str = ";";
const OPEN_BRACE: &str = "{";
const CLOSE_PARENTHESIS: &str = ")";
const DEFAULT: &str = "default";
const CASE: &str = "case";
const BLOCK_PRECEDERS: [&str; 10] = [
    ")", "=>", ";", "{", "}", "else", "try", "finally", "do", ">",
];

/// The bracket structure of one source.
pub(super) struct Brackets<'a> {
    tokens: &'a [EcmaToken],
    block_open: Vec<bool>,
    block_close: Vec<bool>,
    closer: Vec<Option<usize>>,
    block_prefix: Vec<usize>,
    semicolon_prefix: Vec<usize>,
}

// Classifying brackets.
impl<'a> Brackets<'a> {
    /// Analyzes the tokens once.
    pub(super) fn new(tokens: &'a [EcmaToken]) -> Self {
        let size = tokens.len();
        let mut brackets = Self {
            tokens,
            block_open: vec![false; size],
            block_close: vec![false; size],
            closer: vec![None; size],
            block_prefix: vec![0; size + 1],
            semicolon_prefix: vec![0; size + 1],
        };
        brackets.analyze();
        brackets
    }

    /// Whether the token is a brace that opens a block.
    pub(super) fn is_block_open(&self, index: usize) -> bool {
        self.block_open[index]
    }

    /// Whether the token is the brace that closes a block.
    pub(super) fn is_block_close(&self, index: usize) -> bool {
        self.block_close[index]
    }

    /// The index of the bracket that closes an opener, if the token is an opener with a closer.
    pub(super) fn closer_of(&self, index: usize) -> Option<usize> {
        self.closer[index]
    }

    /// Whether a bracket list can break as a group: it has content, no block and no semicolon, and
    /// it does not only wrap one object or array, which breaks inside itself.
    pub(super) fn is_group(&self, open: usize) -> bool {
        let Some(close) = self.closer[open] else {
            return false;
        };
        !self.block_open[open]
            && close > open + 1
            && self.block_prefix[close] == self.block_prefix[open + 1]
            && self.semicolon_prefix[close] == self.semicolon_prefix[open + 1]
            && !self.wraps_one_bracket(open, close)
    }

    fn analyze(&mut self) {
        for index in 0..self.tokens.len() {
            self.block_open[index] = self.text(index) == OPEN_BRACE && self.is_block_brace(index);
        }
        self.pair_brackets();
        for index in 0..self.tokens.len() {
            self.block_prefix[index + 1] =
                self.block_prefix[index] + usize::from(self.block_open[index]);
            self.semicolon_prefix[index + 1] =
                self.semicolon_prefix[index] + usize::from(self.text(index) == SEMICOLON);
            if let Some(close) = self.closer[index].filter(|_| self.block_open[index]) {
                self.block_close[close] = true;
            }
        }
    }
}

// Pairing brackets and reading the code around them.
impl<'a> Brackets<'a> {
    fn pair_brackets(&mut self) {
        let mut open = Vec::new();
        for index in 0..self.tokens.len() {
            let text = self.text(index);
            if text::is_opener(text) {
                open.push(index);
            } else if text::is_closer(text)
                && let Some(opener) = open.pop()
            {
                self.closer[opener] = Some(index);
            }
        }
    }

    fn is_block_brace(&self, index: usize) -> bool {
        let Some(prev) = self.previous_code(index) else {
            return true;
        };
        let word = self.text(prev);
        if word == COLON {
            return !self.is_property_colon(prev);
        }
        BLOCK_PRECEDERS.contains(&word)
            || is_string_literal(word)
            || (text::is_word(word) && !text::is_object_keyword(word))
    }

    /// A colon after an object key, which starts an object as its value.
    fn is_property_colon(&self, colon: usize) -> bool {
        let Some(key) = self.previous_code(colon) else {
            return false;
        };
        // `f(a, b): { ... }`: a closing parenthesis is no key, the brace opens a return type.
        if is_switch_label(self.text(key)) || self.text(key) == CLOSE_PARENTHESIS {
            return false;
        }
        self.previous_code(key)
            .is_some_and(|before| is_property_start(self.text(before)))
    }

    fn wraps_one_bracket(&self, open: usize, close: usize) -> bool {
        let inner = open + 1;
        self.closer[inner] == Some(close - 1) && matches!(self.text(inner), "{" | "[")
    }

    fn previous_code(&self, index: usize) -> Option<usize> {
        (0..index)
            .rev()
            .find(|&candidate| !self.tokens[candidate].comment())
    }

    fn text(&self, index: usize) -> &'a str {
        &self.tokens[index].text
    }
}

/// A module name, as in `declare module "*.vue" {}`, precedes a block, never an object.
fn is_string_literal(word: &str) -> bool {
    word.starts_with('"') || word.starts_with('\'')
}

fn is_switch_label(word: &str) -> bool {
    word == DEFAULT || word == CASE
}

fn is_property_start(word: &str) -> bool {
    word == OPEN_BRACE || word == COMMA
}
