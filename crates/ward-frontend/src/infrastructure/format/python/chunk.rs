//! One piece of the laid-out source, in order: a run of blank lines, an own-line comment or a
//! logical line of code.

use ward_analysis_engine::domain::format::Document;

const DECORATOR: &str = "@";
const DEF: &str = "def";
const CLASS: &str = "class";
const ASYNC: &str = "async";

/// A piece of the laid-out source.
#[derive(Debug, Clone)]
pub(super) enum Chunk {
    /// Blank lines.
    Blank(usize),
    /// An own-line comment, with its indentation.
    Comment(String),
    /// A logical line of code.
    Code(Code),
}

/// A logical line of code.
#[derive(Debug, Clone)]
pub(super) struct Code {
    /// The indentation level.
    pub(super) depth: usize,
    /// The first token.
    pub(super) first: String,
    /// The second token, or an empty text.
    pub(super) second: String,
    /// Whether the line ends with a colon.
    pub(super) opens_block: bool,
    /// The document of the line, indentation included.
    pub(super) doc: Document,
}

impl Chunk {
    pub(super) const fn is_blank(&self) -> bool {
        matches!(self, Self::Blank(_))
    }
}

impl Code {
    pub(super) fn is_decorator(&self) -> bool {
        self.first == DECORATOR
    }

    pub(super) fn is_class(&self) -> bool {
        self.first == CLASS
    }

    pub(super) fn is_def(&self) -> bool {
        self.first == DEF || self.first == ASYNC && self.second == DEF
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(first: &str, second: &str) -> Code {
        Code {
            depth: 0,
            first: first.into(),
            second: second.into(),
            opens_block: false,
            doc: Document::text(""),
        }
    }

    #[test]
    fn a_line_is_classified_by_its_first_two_tokens() {
        assert!(code("@", "x").is_decorator() && code("class", "A").is_class());
        assert!(code("def", "f").is_def() && code("async", "def").is_def());
        assert!(!code("async", "with").is_def() && !code("x", "def").is_def());
        assert!(Chunk::Blank(1).is_blank() && !Chunk::Comment(String::new()).is_blank());
        assert!(!Chunk::Code(code("x", "")).is_blank());
    }
}
