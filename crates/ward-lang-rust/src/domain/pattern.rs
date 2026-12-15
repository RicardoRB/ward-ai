//! Patterns the source writes once and compiles on first use.
use regex::{Captures, Match, Regex};
use std::borrow::Cow;

/// A built-in pattern; one that does not compile matches nothing.
#[derive(Debug)]
pub struct Pattern(Option<Regex>);

impl Pattern {
    /// Compiles `source`.
    #[must_use]
    pub fn new(source: &str) -> Self {
        Self(Regex::new(source).ok())
    }

    /// Whether the pattern matches somewhere in `text`.
    #[must_use]
    pub fn is_match(&self, text: &str) -> bool {
        self.0.as_ref().is_some_and(|regex| regex.is_match(text))
    }

    /// The first match in `text`.
    #[must_use]
    pub fn find<'t>(&self, text: &'t str) -> Option<Match<'t>> {
        self.0.as_ref()?.find(text)
    }

    /// `text` with the first match replaced by `with`.
    #[must_use]
    pub fn replace<'t>(&self, text: &'t str, with: &str) -> Cow<'t, str> {
        self.0.as_ref().map_or(Cow::Borrowed(text), |regex| regex.replace(text, with))
    }

    /// The groups of the first match in `text`.
    #[must_use]
    pub fn captures<'t>(&self, text: &'t str) -> Option<Captures<'t>> {
        self.0.as_ref()?.captures(text)
    }

    /// The groups of every match in `text`.
    #[must_use]
    pub fn captures_all<'t>(&self, text: &'t str) -> Vec<Captures<'t>> {
        self.0.as_ref().map(|regex| regex.captures_iter(text).collect()).unwrap_or_default()
    }

    /// `text` with every match replaced by `with`.
    #[must_use]
    pub fn replace_all<'t>(&self, text: &'t str, with: &str) -> Cow<'t, str> {
        self.0.as_ref().map_or(Cow::Borrowed(text), |regex| regex.replace_all(text, with))
    }
}
