//! A regular expression written in the source, which matches nothing when it does not compile.
use regex::{Captures, Regex};
use std::borrow::Cow;

/// A pattern that is a constant of the code. One that fails to compile never matches, so a lookup
/// has no way to fail; the test of each pattern's module shows it compiles.
pub struct Pattern(Option<Regex>);

impl Pattern {
    /// The pattern `source`.
    #[must_use]
    pub fn new(source: &str) -> Self {
        Self(Regex::new(source).ok())
    }

    /// Whether the pattern matches anywhere in `text`.
    #[must_use]
    pub fn is_match(&self, text: &str) -> bool {
        self.0.as_ref().is_some_and(|regex| regex.is_match(text))
    }

    /// The first match of `text`, with its groups.
    #[must_use]
    pub fn captures<'t>(&self, text: &'t str) -> Option<Captures<'t>> {
        self.0.as_ref()?.captures(text)
    }

    /// Every match of `text`, with its groups.
    pub fn captures_iter<'t>(&self, text: &'t str) -> impl Iterator<Item = Captures<'t>> {
        self.0.iter().flat_map(move |regex| regex.captures_iter(text))
    }

    /// How many times the pattern matches in `text`.
    #[must_use]
    pub fn count(&self, text: &str) -> usize {
        self.0.as_ref().map_or(0, |regex| regex.find_iter(text).count())
    }

    /// `text` with the first match replaced by `with`.
    #[must_use]
    pub fn replace<'t>(&self, text: &'t str, with: &str) -> Cow<'t, str> {
        self.0.as_ref().map_or(Cow::Borrowed(text), |regex| regex.replace(text, with))
    }

    /// `text` with every match replaced by `with`.
    #[must_use]
    pub fn replace_all<'t>(&self, text: &'t str, with: &str) -> Cow<'t, str> {
        self.0.as_ref().map_or(Cow::Borrowed(text), |regex| regex.replace_all(text, with))
    }

    /// Whether the pattern compiled.
    #[must_use]
    pub fn compiled(&self) -> bool {
        self.0.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::Pattern;

    #[test]
    fn a_pattern_finds_counts_and_replaces() {
        let pattern = Pattern::new(r"(\d+)");
        assert!(pattern.is_match("a1"));
        assert_eq!(&pattern.captures("a12b").expect("a match")[1], "12");
        assert_eq!(pattern.captures_iter("1 22").count(), 2);
        assert_eq!(pattern.count("1 22 x"), 2);
        assert_eq!(pattern.replace("1 2", "#"), "# 2");
        assert_eq!(pattern.replace_all("1 2", "#"), "# #");
    }

    #[test]
    fn a_pattern_that_does_not_compile_matches_nothing() {
        let pattern = Pattern::new("(");
        assert!(!pattern.compiled());
        assert!(!pattern.is_match("("));
        assert!(pattern.captures("(").is_none());
        assert_eq!(pattern.captures_iter("(").count(), 0);
        assert_eq!(pattern.count("("), 0);
        assert_eq!(pattern.replace("(", "x"), "(");
        assert_eq!(pattern.replace_all("(", "x"), "(");
    }
}
