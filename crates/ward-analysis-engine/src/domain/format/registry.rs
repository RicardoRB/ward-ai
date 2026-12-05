//! The formatter and its parser for each language.

use std::collections::BTreeMap;
use ward_analysis_api::domain::format::{FormatSyntax, SourceFormatter};
use ward_analysis_api::domain::ir::AnalysisLanguage;

/// One language's formatter paired with the parser that [`super::FormatSafety`] uses to check its
/// output.
pub struct FormatterEntry {
    /// The formatter.
    pub formatter: Box<dyn SourceFormatter>,
    /// The parser for the formatter's language.
    pub syntax: Box<dyn FormatSyntax>,
}

/// The formatters by language, in language order.
#[derive(Default)]
pub struct FormatterRegistry {
    formatters: BTreeMap<AnalysisLanguage, FormatterEntry>,
}

impl FormatterRegistry {
    /// An empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the entry for the language its formatter handles; a second entry replaces the first.
    #[must_use]
    pub fn with(mut self, entry: FormatterEntry) -> Self {
        self.formatters.insert(entry.formatter.language(), entry);
        self
    }

    /// The formatter for a language, or none when the language has none.
    #[must_use]
    pub fn find(&self, language: AnalysisLanguage) -> Option<&FormatterEntry> {
        self.formatters.get(&language)
    }

    /// The languages that have a formatter, in order.
    pub fn languages(&self) -> impl Iterator<Item = AnalysisLanguage> + '_ {
        self.formatters.keys().copied()
    }
}
