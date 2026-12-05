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

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::format::{
        FormatOption, FormatOptions, FormatResult, FormatSyntaxTree,
    };

    struct Fake(AnalysisLanguage, &'static str);

    impl SourceFormatter for Fake {
        fn language(&self) -> AnalysisLanguage {
            self.0
        }
        fn options(&self) -> Vec<FormatOption> {
            Vec::new()
        }
        fn format(&self, _: &str, _: &FormatOptions) -> FormatResult {
            FormatResult::Formatted(self.1.to_owned())
        }
    }

    struct Nothing;

    impl FormatSyntax for Nothing {
        fn parse(&self, _: &str) -> FormatSyntaxTree {
            FormatSyntaxTree::default()
        }
    }

    fn entry(language: AnalysisLanguage, output: &'static str) -> FormatterEntry {
        FormatterEntry { formatter: Box::new(Fake(language, output)), syntax: Box::new(Nothing) }
    }

    #[test]
    fn a_language_without_an_entry_has_no_formatter() {
        let registry = FormatterRegistry::new().with(entry(AnalysisLanguage::Python, "p"));
        let missing = registry.find(AnalysisLanguage::Java);
        let present = registry.find(AnalysisLanguage::Python);
        assert!(missing.is_none());
        assert!(present.is_some());
    }

    #[test]
    fn languages_are_listed_in_order_and_a_second_entry_replaces_the_first() {
        let registry = FormatterRegistry::new()
            .with(entry(AnalysisLanguage::Python, "first"))
            .with(entry(AnalysisLanguage::Java, "j"))
            .with(entry(AnalysisLanguage::Python, "second"));
        let languages: Vec<AnalysisLanguage> = registry.languages().collect();
        assert_eq!(languages, [AnalysisLanguage::Java, AnalysisLanguage::Python]);
        let found = registry.find(AnalysisLanguage::Python).expect("python");
        assert_eq!(found.formatter.format("", &FormatOptions::default()), FormatResult::Formatted("second".into()));
    }
}
