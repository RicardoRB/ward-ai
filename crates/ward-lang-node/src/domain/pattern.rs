//! Patterns the source writes once and compiles on first use.
use ward_analysis_engine::domain::regex::{Captures, JavaRegex};

/// A built-in pattern; one that does not compile matches nothing.
#[derive(Debug, Clone)]
pub struct Pattern(Option<JavaRegex>);

/// Compiles a built-in pattern.
#[must_use]
pub fn pattern(source: &str) -> Pattern {
    Pattern::new(source)
}

impl Pattern {
    /// Compiles `source`.
    #[must_use]
    pub fn new(source: &str) -> Self {
        Self(JavaRegex::new(source).ok())
    }

    /// Whether the pattern matches somewhere in `text`.
    #[must_use]
    pub fn is_match(&self, text: &str) -> bool {
        self.0.as_ref().is_some_and(|regex| regex.is_match(text))
    }

    /// Whether the pattern matches the whole of `text`.
    #[must_use]
    pub fn is_whole_match(&self, text: &str) -> bool {
        self.0.as_ref().is_some_and(|regex| regex.is_whole_match(text))
    }

    /// The groups of the first match in `text`.
    #[must_use]
    pub fn captures(&self, text: &str) -> Option<Captures> {
        self.0.as_ref()?.captures(text)
    }

    /// The groups of the match of the whole `text`.
    #[must_use]
    pub fn whole_captures(&self, text: &str) -> Option<Captures> {
        self.0.as_ref()?.whole_captures(text)
    }

    /// The groups of every match in `text`.
    #[must_use]
    pub fn captures_all(&self, text: &str) -> Vec<Captures> {
        self.0.as_ref().map(|regex| regex.captures_all(text)).unwrap_or_default()
    }

    /// The character range of every match in `text`.
    #[must_use]
    pub fn find_all(&self, text: &str) -> Vec<(usize, usize)> {
        self.0.as_ref().map(|regex| regex.find_all(text)).unwrap_or_default()
    }
}
