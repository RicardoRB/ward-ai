//! A pattern written in the source of a check. A pattern that does not compile matches nothing
//! and is logged, so a mistake in one check never stops the analysis of a project.
use ward_analysis_engine::domain::regex::{Captures, JavaRegex};

/// A compiled built-in pattern, or nothing when the source does not compile.
#[derive(Debug, Clone)]
pub struct Builtin(Option<JavaRegex>);

impl Builtin {
    #[must_use]
    pub fn new(source: &str) -> Self {
        match JavaRegex::new(source) {
            Ok(regex) => Self(Some(regex)),
            Err(error) => {
                log::error!("event=builtin-pattern-invalid reason={}", error.reason());
                Self(None)
            }
        }
    }

    #[must_use]
    pub fn is_match(&self, text: &str) -> bool {
        self.0.as_ref().is_some_and(|regex| regex.is_match(text))
    }

    #[must_use]
    pub fn is_whole_match(&self, text: &str) -> bool {
        self.0
            .as_ref()
            .is_some_and(|regex| regex.is_whole_match(text))
    }

    #[must_use]
    pub fn captures(&self, text: &str) -> Option<Captures> {
        self.0.as_ref()?.captures(text)
    }

    #[must_use]
    pub fn captures_all(&self, text: &str) -> Vec<Captures> {
        self.0
            .as_ref()
            .map(|regex| regex.captures_all(text))
            .unwrap_or_default()
    }

    #[must_use]
    pub fn whole_captures(&self, text: &str) -> Option<Captures> {
        self.0.as_ref()?.whole_captures(text)
    }

    #[must_use]
    pub fn find_all(&self, text: &str) -> Vec<(usize, usize)> {
        self.0
            .as_ref()
            .map(|regex| regex.find_all(text))
            .unwrap_or_default()
    }
}

impl From<JavaRegex> for Builtin {
    fn from(regex: JavaRegex) -> Self {
        Self(Some(regex))
    }
}
