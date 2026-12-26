//! The check that the tests of recent syntax share.

use std::collections::BTreeMap;
use ward_analysis_api::domain::format::{FormatOptions, FormatResult, FormatSyntax, SourceFormatter};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::format::FormatSafety;

/// A language with its parser and its formatter.
pub struct Language {
    pub language: AnalysisLanguage,
    pub path: &'static str,
    pub frontend: &'static dyn LanguageFrontend,
    pub formatter: &'static dyn SourceFormatter,
    pub syntax: &'static dyn FormatSyntax,
}

/// The number of syntax findings of a source.
pub fn findings(of: &Language, text: &str) -> usize {
    let unit = SourceUnit::new(of.path, of.language, text).unwrap();
    of.frontend.parse(&unit).diagnostics.len()
}

/// Each source parses, formats without a change of its tokens and formats to itself a second time.
pub fn check(of: &Language, sources: &[&str]) {
    let safety = FormatSafety::new(of.syntax);
    let options = FormatOptions::new(BTreeMap::new());
    for source in sources {
        assert_eq!(findings(of, source), 0, "syntax finding in:\n{source}");
        let formatted = match safety.format_safely(of.formatter, &options, source) {
            FormatResult::Formatted(text) => text,
            FormatResult::Unchanged => (*source).to_owned(),
            refused @ FormatResult::Refused { .. } => panic!("{refused:?} for:\n{source}"),
        };
        let words = |text: &str| text.split_whitespace().collect::<String>();
        assert_eq!(words(&formatted), words(source), "the formatter changed the code");
        let again = safety.format_safely(of.formatter, &options, &formatted);
        assert_eq!(again, FormatResult::Unchanged, "a second run of:\n{formatted}");
    }
}
