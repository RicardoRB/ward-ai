//! The Java formatter.

use super::builder::Builder;
use super::parse::parse;
use ward_frontend_core::infrastructure::format::options::{INDENT_WIDTH, LINE_WIDTH, MAX_BLANK_LINES, declared, integer, outcome, print_style, syntax_refusal};
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptions, FormatResult, SourceFormatter,
};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::DocPrinter;

const CONTINUATION_INDENT_SIZE: &str = "continuation-indent-size";
const DEFAULT_LINE_WIDTH: i32 = 100;
const DEFAULT_INDENT: i32 = 4;
const DEFAULT_CONTINUATION: i32 = 8;
const DEFAULT_BLANK_LINES: i32 = 1;
const UNBALANCED_REASON: &str = "unbalanced brackets";

/// Formats Java source in Ward style. It changes only line breaks, indentation and spaces: every
/// token and comment is written as it was, and `FormatSafety` checks that before any write.
#[derive(Debug, Clone, Copy, Default)]
pub struct JavaFormatter;

impl SourceFormatter for JavaFormatter {
    fn language(&self) -> AnalysisLanguage {
        AnalysisLanguage::Java
    }

    fn options(&self) -> Vec<FormatOption> {
        declared(&[
            (LINE_WIDTH, DEFAULT_LINE_WIDTH),
            (INDENT_WIDTH, DEFAULT_INDENT),
            (CONTINUATION_INDENT_SIZE, DEFAULT_CONTINUATION),
            (MAX_BLANK_LINES, DEFAULT_BLANK_LINES),
        ])
    }

    fn format(&self, source: &str, options: &FormatOptions) -> FormatResult {
        let parsed = match parse(source) {
            Ok(parsed) => parsed,
            Err(line) => return syntax_refusal(line),
        };
        let indent = integer(options, INDENT_WIDTH, DEFAULT_INDENT);
        let style = print_style(options, DEFAULT_LINE_WIDTH, DEFAULT_INDENT);
        let levels = integer(options, CONTINUATION_INDENT_SIZE, DEFAULT_CONTINUATION)
            .checked_div(indent)
            .unwrap_or(0);
        let max_blank = integer(options, MAX_BLANK_LINES, DEFAULT_BLANK_LINES);
        let builder = Builder::new(
            &parsed.atoms,
            &parsed.facts,
            usize::try_from(max_blank).unwrap_or(0),
            usize::try_from(levels).unwrap_or(0),
        );
        let Ok(document) = builder.build() else {
            return FormatResult::Refused {
                reason: UNBALANCED_REASON.to_owned(),
                line: 1,
            };
        };
        outcome(DocPrinter::new(style).print(&document), source)
    }
}
