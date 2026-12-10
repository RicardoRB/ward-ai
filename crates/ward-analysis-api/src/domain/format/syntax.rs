//! The tokens and rules a formatter reads, without the parser that made them.

/// A token of the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatToken {
    /// The token type.
    pub token_type: String,
    /// The text.
    pub text: String,
    /// The 1-based line.
    pub line: usize,
}

/// A rule of the parse tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatRule {
    /// The rule name.
    pub kind: String,
    /// The 1-based line where it starts.
    pub line: usize,
}

/// What a formatter needs to know about a parsed source.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FormatSyntaxTree {
    /// The line of the first syntax error, if the source has one.
    pub error_line: Option<usize>,
    /// The tokens, in order.
    pub tokens: Vec<FormatToken>,
    /// The rules, in order.
    pub rules: Vec<FormatRule>,
}

/// Parses a source for a formatter.
pub trait FormatSyntax {
    /// The tokens and rules of `source`.
    fn parse(&self, source: &str) -> FormatSyntaxTree;
}
