//! One layout token: a code token, a comment or a template literal or JSX element as one token.

/// The kinds of token the formatter sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A token of the program.
    Code,
    /// A comment that ends its line.
    LineComment,
    /// A comment that may span lines.
    BlockComment,
}

/// One code token, a comment or a template literal, with the whitespace that came before it. A
/// template literal is one token whose text is its exact source, so its spacing never changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct EcmaToken {
    /// The token text exactly as written.
    pub(super) text: String,
    /// The line where the token starts, from 1.
    pub(super) line: usize,
    /// Whether the token is code or a comment.
    pub(super) kind: Kind,
    /// Whether whitespace separated it from the token before.
    pub(super) space_before: bool,
}

impl EcmaToken {
    /// The last line the token touches.
    pub(super) fn end_line(&self) -> usize {
        self.line + self.text.matches('\n').count()
    }

    /// Whether the token is a line or block comment.
    pub(super) fn comment(&self) -> bool {
        self.kind != Kind::Code
    }
}
