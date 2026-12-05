//! Regular expressions with the meaning of `java.util.regex` (#1038). Every rule pattern keeps its
//! Java text and is compiled through [`java_compat`], which gives `$`, `.`, `\w \d \s` and `\b`
//! their Java meaning on `fancy-regex`.
//!
//! `\b` becomes a pair of look-arounds, which sends the pattern to the backtracking VM of
//! `fancy-regex`; a pattern that backtracks past the engine's limit counts as no match.

mod java_compat;

pub use java_compat::java_compat;

use fancy_regex::Regex;
use std::fmt;

/// A pattern `fancy-regex` could not compile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexError {
    pattern: String,
    reason: String,
}

impl RegexError {
    /// The reason, without the pattern.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl fmt::Display for RegexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.pattern, self.reason)
    }
}

impl std::error::Error for RegexError {}

/// A compiled Java pattern.
#[derive(Debug, Clone)]
pub struct JavaRegex {
    pattern: String,
    regex: Regex,
    whole: Regex,
}

impl JavaRegex {
    /// Compiles a pattern written for `java.util.regex`.
    ///
    /// # Errors
    /// Fails when the pattern is not valid, or uses a construct `fancy-regex` lacks.
    pub fn new(pattern: &str) -> Result<Self, RegexError> {
        let compiled = java_compat(pattern);
        let failed = |error: fancy_regex::Error| RegexError {
            pattern: pattern.to_owned(),
            reason: error.to_string(),
        };
        let regex = Regex::new(&compiled).map_err(failed)?;
        let whole = Regex::new(&format!("\\A(?:{compiled})\\z")).map_err(failed)?;
        Ok(Self {
            pattern: pattern.to_owned(),
            regex,
            whole,
        })
    }

    /// Whether the pattern matches all of `text`, like `Matcher#matches`.
    #[must_use]
    pub fn is_whole_match(&self, text: &str) -> bool {
        self.whole.is_match(text).unwrap_or(false)
    }

    /// The Java text the regex was compiled from.
    #[must_use]
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// Whether the pattern is found anywhere in `text`, like `Matcher#find`.
    #[must_use]
    pub fn is_match(&self, text: &str) -> bool {
        self.regex.is_match(text).unwrap_or(false)
    }

    /// The matches as `(start, end)` in code points, like repeated `Matcher#find`. Matches come in
    /// order, so each offset counts only the text since the one before.
    #[must_use]
    pub fn find_all(&self, text: &str) -> Vec<(usize, usize)> {
        let (mut byte, mut points) = (0, 0);
        let mut advance = |to: usize| {
            points += text[byte..to].chars().count();
            byte = to;
            points
        };
        self.regex
            .find_iter(text)
            .map_while(Result::ok)
            .map(|found| (advance(found.start()), advance(found.end())))
            .collect()
    }
}
