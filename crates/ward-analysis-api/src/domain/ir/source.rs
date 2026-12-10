//! A file as the analysis reads it.

use super::finding::AnalysisLanguage;
use crate::domain::error::InvalidArgument;

fn check_path(path: &str) -> Result<(), InvalidArgument> {
    if path.contains('\\') {
        return Err(InvalidArgument::new("path must use / separators"));
    }
    Ok(())
}

/// A source file: its path with `/` separators, its language and its text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SourceUnit {
    path: String,
    language: AnalysisLanguage,
    text: String,
}

impl SourceUnit {
    /// A unit, or the rule it breaks.
    ///
    /// # Errors
    /// Fails when the path holds a backslash.
    pub fn new(
        path: impl Into<String>,
        language: AnalysisLanguage,
        text: impl Into<String>,
    ) -> Result<Self, InvalidArgument> {
        let path = path.into();
        check_path(&path)?;
        Ok(Self {
            path,
            language,
            text: text.into(),
        })
    }

    /// The path, with `/` separators.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The language of the file.
    #[must_use]
    pub const fn language(&self) -> AnalysisLanguage {
        self.language
    }

    /// The text of the file.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// A text file of any kind with its ASCII-lowercase copy, for the text rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFile {
    path: String,
    text: String,
    lower: String,
}

impl TextFile {
    /// The path of a text that is not a file.
    pub const NO_PATH: &'static str = "";

    /// A file whose lowercase copy is computed from its text.
    ///
    /// # Errors
    /// Fails when the path holds a backslash.
    pub fn new(path: impl Into<String>, text: impl Into<String>) -> Result<Self, InvalidArgument> {
        let text = text.into();
        let lower = text.to_ascii_lowercase();
        Self::with_lower(path, text, lower)
    }

    /// A file with a lowercase copy the caller made.
    ///
    /// # Errors
    /// Fails when the path holds a backslash or the copy has another length than the text.
    pub fn with_lower(
        path: impl Into<String>,
        text: impl Into<String>,
        lower: impl Into<String>,
    ) -> Result<Self, InvalidArgument> {
        let (path, text, lower) = (path.into(), text.into(), lower.into());
        check_path(&path)?;
        if lower.len() != text.len() {
            return Err(InvalidArgument::new("lower must have the length of text"));
        }
        Ok(Self { path, text, lower })
    }

    /// The path, with `/` separators, or [`TextFile::NO_PATH`].
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text with `A`-`Z` made lowercase and every other character kept.
    #[must_use]
    pub fn lower(&self) -> &str {
        &self.lower
    }

    /// Whether the text has a path.
    #[must_use]
    pub const fn has_path(&self) -> bool {
        !self.path.is_empty()
    }
}
