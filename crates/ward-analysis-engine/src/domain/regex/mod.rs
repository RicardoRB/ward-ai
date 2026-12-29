//! Regular expressions with the meaning of `java.util.regex` (#1038). Every rule pattern keeps its
//! Java text and is compiled through [`java_compat`], which gives `$`, `.`, `\w \d \s` and `\b`
//! their Java meaning on `fancy-regex`.
//!
//! `\b` becomes a pair of look-arounds, which sends the pattern to the backtracking VM of
//! `fancy-regex`; a pattern that backtracks past the engine's limit counts as no match.

mod builtin;
mod java_compat;
mod patterns;
mod properties;

pub use builtin::{Builtin, StdBuiltin, built_in_pattern_report, literal_arguments};
pub use java_compat::java_compat;
pub use patterns::Patterns;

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

    /// The first match of the pattern in `text`, with its groups, like `Matcher#find`.
    #[must_use]
    pub fn captures(&self, text: &str) -> Option<Captures> {
        self.regex
            .captures(text)
            .ok()
            .flatten()
            .map(|found| Captures::of(text, &found))
    }

    /// Every match with its groups, like repeated `Matcher#find`.
    #[must_use]
    pub fn captures_all(&self, text: &str) -> Vec<Captures> {
        self.regex
            .captures_iter(text)
            .map_while(Result::ok)
            .map(|found| Captures::of(text, &found))
            .collect()
    }

    /// Like [`captures_all`](Self::captures_all), but `None` when the engine gave up on `text`
    /// (it backtracked past its limit), so a caller can tell that from no match.
    #[must_use]
    pub fn captures_all_within(&self, text: &str) -> Option<Vec<Captures>> {
        let mut all = Vec::new();
        for found in self.regex.captures_iter(text) {
            all.push(Captures::of(text, &found.ok()?));
        }
        Some(all)
    }

    /// The groups of the match when the pattern matches all of `text`, like `Matcher#matches`.
    #[must_use]
    pub fn whole_captures(&self, text: &str) -> Option<Captures> {
        self.whole
            .captures(text)
            .ok()
            .flatten()
            .map(|found| Captures::of(text, &found))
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

/// The groups of one match: the text of each, and where it starts and ends in code points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captures {
    groups: Vec<Option<(usize, usize, String)>>,
}

impl Captures {
    fn of(text: &str, found: &fancy_regex::Captures<'_>) -> Self {
        let points = |byte: usize| text[..byte].chars().count();
        let groups = (0..found.len())
            .map(|index| {
                found
                    .get(index)
                    .map(|m| (points(m.start()), points(m.end()), m.as_str().to_owned()))
            })
            .collect();
        Self { groups }
    }

    /// The text of group `index` (0 is the whole match), or `None` when it did not take part.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&str> {
        self.groups
            .get(index)
            .and_then(|group| group.as_ref())
            .map(|(_, _, text)| text.as_str())
    }

    /// The number of groups after the whole match.
    #[must_use]
    pub fn group_count(&self) -> usize {
        self.groups.len().saturating_sub(1)
    }

    /// The text of group `index`, empty when it did not take part.
    #[must_use]
    pub fn text(&self, index: usize) -> &str {
        self.get(index).unwrap_or_default()
    }

    /// Where group `index` starts and ends, in code points.
    #[must_use]
    pub fn range(&self, index: usize) -> Option<(usize, usize)> {
        self.groups
            .get(index)
            .and_then(|group| group.as_ref())
            .map(|(start, end, _)| (*start, *end))
    }
}
