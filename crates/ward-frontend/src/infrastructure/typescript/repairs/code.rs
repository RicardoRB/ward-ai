//! The tokens of a JavaScript file with their brackets and line breaks, for the repairs that need
//! to know what surrounds a word.

use crate::infrastructure::typescript::flow::kind::Kind;
use crate::infrastructure::typescript::flow::lexer::Raw;
use crate::infrastructure::typescript::flow::lexer_default::is_line_terminator;

/// One token on the default channel, `chars[start..stop]`.
pub(super) struct Token {
    pub(super) kind: Kind,
    pub(super) text: String,
    pub(super) start: usize,
    pub(super) stop: usize,
    /// Whether a line breaks before the token, also inside a comment.
    pub(super) on_new_line: bool,
    /// The index of the bracket that this bracket closes or that closes it.
    pub(super) pair: Option<usize>,
    /// The index of the innermost open bracket around the token.
    pub(super) around: Option<usize>,
}

pub(super) struct Code {
    pub(super) tokens: Vec<Token>,
}

impl Code {
    /// The tokens on the default channel of what the lexer read from `chars`.
    pub(super) fn from_raws(chars: &[char], raws: &[Raw]) -> Self {
        let mut tokens: Vec<Token> = Vec::new();
        let mut open: Vec<usize> = Vec::new();
        for raw in raws.iter().copied().filter(|raw| raw.default) {
            let text: String = chars[raw.start..raw.stop].iter().collect();
            let before = tokens.last().map_or(0, |token| token.stop);
            let at = tokens.len();
            let closes = matches!(text.as_str(), ")" | "]" | "}").then(|| open.pop()).flatten();
            if let Some(opener) = closes {
                tokens[opener].pair = Some(at);
            }
            tokens.push(Token {
                kind: raw.kind,
                start: raw.start,
                stop: raw.stop,
                on_new_line: chars[before..raw.start].iter().any(|c| is_line_terminator(*c)),
                pair: closes,
                around: open.last().copied(),
                text,
            });
            if matches!(tokens[at].text.as_str(), "(" | "[" | "{") || tokens[at].kind == Kind::TemplateStringStartExpression {
                open.push(at);
            }
        }
        Self { tokens }
    }

    /// The text of the token at `at`, or `""` outside the file.
    pub(super) fn text(&self, at: usize) -> &str {
        self.tokens.get(at).map_or("", |token| &token.text)
    }

    /// The text of the token `back` places before `at`, or `""` before the file.
    pub(super) fn before(&self, at: usize, back: usize) -> &str {
        at.checked_sub(back).map_or("", |index| self.text(index))
    }

    pub(super) fn on_new_line(&self, at: usize) -> bool {
        self.tokens.get(at).is_some_and(|token| token.on_new_line)
    }

    pub(super) fn is_word(&self, at: usize) -> bool {
        self.text(at).starts_with(|c: char| c.is_alphabetic() || matches!(c, '_' | '$' | '#'))
    }

    /// The token before `at` in the same brackets; a bracket pair counts as its opening bracket.
    pub(super) fn sibling_before(&self, at: usize) -> Option<usize> {
        let before = at.checked_sub(1).filter(|before| Some(*before) != self.tokens[at].around)?;
        match self.text(before) {
            ")" | "]" | "}" => self.tokens[before].pair,
            _ => Some(before),
        }
    }

    /// Whether the token at `at` is the first of its line and the line before ends with a value, so
    /// a word there starts a statement or a class member.
    pub(super) fn starts_after_line_break(&self, at: usize) -> bool {
        let value = |text: &str| text.ends_with(|c: char| c.is_alphanumeric() || "_$)]}\"'`".contains(c));
        self.on_new_line(at) && self.is_word(at) && value(self.before(at, 1))
    }

    /// Whether the token at `at` is a direct part of a class body.
    pub(super) fn in_class_body(&self, at: usize) -> bool {
        let Some(open) = self.tokens[at].around.filter(|open| self.text(*open) == "{") else {
            return false;
        };
        let head = std::iter::successors(self.sibling_before(open), |before| self.sibling_before(*before));
        head.take_while(|before| self.is_word(*before) || matches!(self.text(*before), "." | "(" | "["))
            .any(|before| self.text(before) == "class")
    }
}
