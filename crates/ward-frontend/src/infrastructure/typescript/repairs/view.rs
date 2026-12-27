//! The tokens of a text as the repairs read them: the lexer's, with their brackets and line breaks,
//! and the text with its comments and strings blanked.

use super::code::Code;
use super::separators::normalize_line_breaks;
use crate::infrastructure::repair::{Edit, Tokens};
use crate::infrastructure::typescript::flow::kind::Kind;
use crate::infrastructure::typescript::flow::lexer::{Jsx, Raw, lex_dialect};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

/// The tokens before and from a token that its sign holds.
const BEFORE: usize = 2;
const AFTER: usize = 2;

/// The tokens of one text. Every range is in bytes, while `code` counts characters.
pub(super) struct View {
    /// The parse text before any repair.
    pub(super) text: String,
    /// `text` with the contents of its comments, strings, regexes and JSX text overwritten by
    /// spaces, line breaks kept: what a repair that reads words and signs looks at.
    pub(super) words: String,
    /// The tokens, at character offsets of `text`.
    pub(super) code: Code,
    /// The characters of `text`.
    pub(super) chars: Vec<char>,
    /// The characters the tokens were read from: `text`, or for JavaScript `text` with its line
    /// breaks and HTML comments written as tree-sitter reads them.
    pub(super) lexed: Vec<char>,
    /// The byte of each character of `text`, and the length of the text.
    bytes: Vec<usize>,
}

impl View {
    /// The tokens of `text`; `javascript` reads lone carriage returns, HTML comments and line
    /// breaks in comments as line breaks and line comments.
    pub(super) fn of(text: &str, jsx: Jsx, javascript: bool) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let lexed = if javascript { normalize_line_breaks(&chars) } else { chars.clone() };
        let bytes = text.char_indices().map(|(byte, _)| byte).chain([text.len()]).collect();
        let raws = lex_dialect(&lexed, jsx);
        let mut view = Self { text: text.to_owned(), words: String::new(), code: Code::from_raws(&lexed, &raws), chars, lexed, bytes };
        view.words = view.blanked(&raws);
        view
    }

    /// `text` with what is no code overwritten by spaces.
    fn blanked(&self, raws: &[Raw]) -> String {
        let mut out = self.text.clone().into_bytes();
        for raw in raws {
            let inner = match raw.kind {
                Kind::MultiLineComment | Kind::SingleLineComment | Kind::HtmlComment | Kind::CDataComment => 0..0,
                Kind::TemplateStringAtom | Kind::TemplateStringEscapeAtom | Kind::JsxText => 0..0,
                Kind::StringLiteral | Kind::JsxStringLiteral => 1..1,
                Kind::RegularExpressionLiteral => 1..self.flags(raw) + 1,
                _ => continue,
            };
            let start = raw.start + inner.start;
            let end = raw.stop.saturating_sub(inner.end).max(start);
            out[self.bytes[start]..self.bytes[end]].iter_mut().filter(|b| !matches!(b, b'\n' | b'\r')).for_each(|b| *b = b' ');
        }
        String::from_utf8(out).unwrap_or_else(|_| self.text.clone())
    }

    /// The number of characters of the flags of a regular expression.
    fn flags(&self, regex: &Raw) -> usize {
        let body = &self.lexed[regex.start..regex.stop];
        body.iter().rev().take_while(|&&c| c != '/').count()
    }

    /// The byte of the character `at`.
    pub(super) fn byte(&self, at: usize) -> usize {
        self.bytes[at]
    }

    /// The bytes of token `i`.
    pub(super) fn range(&self, i: usize) -> Range<usize> {
        self.bytes[self.code.tokens[i].start]..self.bytes[self.code.tokens[i].stop]
    }

    /// The byte where token `i` ends.
    pub(super) fn end(&self, i: usize) -> usize {
        self.range(i).end
    }

    /// The byte where the token before `i` ends.
    pub(super) fn end_before(&self, i: usize) -> usize {
        i.checked_sub(1).map_or(0, |before| self.end(before))
    }

    /// The code before byte `at`.
    pub(super) fn head(&self, at: usize) -> &str {
        &self.words[..at]
    }

    /// The code from byte `at` on.
    pub(super) fn rest(&self, at: usize) -> &str {
        &self.words[at..]
    }

    /// The byte where the line of byte `at` starts.
    pub(super) fn line_start(&self, at: usize) -> usize {
        self.text[..at].rfind('\n').map_or(0, |newline| newline + 1)
    }

    /// The first byte of the token `i` when it is the whole word `word`.
    pub(super) fn is(&self, i: usize, word: &str) -> Option<usize> {
        (self.code.text(i) == word).then(|| self.range(i).start)
    }
}

impl View {
    /// The text of `range`, which lies between two tokens, with its line breaks as tree-sitter
    /// reads them.
    pub(super) fn gap(&self, from: usize, to: usize) -> Vec<char> {
        self.lexed[from..to].to_vec()
    }
}

impl Tokens for View {
    fn count(&self) -> usize {
        self.code.tokens.len()
    }

    fn start(&self, index: usize) -> usize {
        self.range(index).start
    }

    /// The word or sign of the token and the types of its neighbours, with their line breaks.
    fn sign(&self, index: usize) -> u64 {
        let mut hash = DefaultHasher::new();
        let word = &self.code.tokens[index];
        (word.kind != Kind::JsxText && word.kind != Kind::StringLiteral).then_some(&word.text).hash(&mut hash);
        let from = index.saturating_sub(BEFORE);
        for token in self.code.tokens.iter().take(index + AFTER).skip(from) {
            (token.kind, token.on_new_line).hash(&mut hash);
        }
        hash.finish()
    }
}

/// `text` written over the bytes it covers from `at`.
pub(super) fn write(at: usize, text: &str) -> Edit {
    Edit { range: at..at + text.len(), replacement: text.to_owned() }
}

/// `text` inserted before the byte `at`.
pub(super) fn insert(at: usize, text: &str) -> Edit {
    Edit { range: at..at, replacement: text.to_owned() }
}

impl View {
    /// The bytes of `range` overwritten by spaces, line breaks kept.
    pub(super) fn blank(&self, range: Range<usize>) -> Edit {
        let spaces = self.text.as_bytes()[range.clone()]
            .iter()
            .map(|&b| if matches!(b, b'\n' | b'\r') { char::from(b) } else { ' ' })
            .collect();
        Edit { range, replacement: spaces }
    }

    /// The edits that turn the bytes of `range` into `new`, which is as long as they are; none when
    /// they already are.
    pub(super) fn change(&self, range: Range<usize>, new: &[u8]) -> Vec<Edit> {
        let old = &self.text.as_bytes()[range.clone()];
        let Some(first) = old.iter().zip(new).position(|(a, b)| a != b) else {
            return Vec::new();
        };
        let last = old.iter().zip(new).rposition(|(a, b)| a != b).unwrap_or(first);
        let replacement = String::from_utf8(new[first..=last].to_vec()).unwrap_or_default();
        vec![Edit { range: range.start + first..range.start + last + 1, replacement }]
    }
}
