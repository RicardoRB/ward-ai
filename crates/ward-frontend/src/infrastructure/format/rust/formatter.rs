//! The Rust formatter.

use super::builder::Builder;
use super::parse::parse;
use super::spacing::Spacing;
use super::{kinds, roles};
use ward_frontend_core::infrastructure::format::options::{INDENT_WIDTH, LINE_WIDTH, MAX_BLANK_LINES, declared, integer, one_final_newline, outcome, print_style, syntax_refusal};
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptions, FormatResult, SourceFormatter,
};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::DocPrinter;

const DEFAULT_LINE_WIDTH: i32 = 100;
const DEFAULT_INDENT: i32 = 4;
const DEFAULT_BLANK_LINES: i32 = 1;

/// Formats Rust like rustfmt's defaults, changing only whitespace. The layout reads only the
/// source's line breaks and never moves one, so a second pass gives the same text. Output uses LF
/// line endings and ends with exactly one newline.
#[derive(Debug, Clone, Copy, Default)]
pub struct RustFormatter;

impl SourceFormatter for RustFormatter {
    fn language(&self) -> AnalysisLanguage {
        AnalysisLanguage::Rust
    }

    fn options(&self) -> Vec<FormatOption> {
        declared(&[
            (LINE_WIDTH, DEFAULT_LINE_WIDTH),
            (INDENT_WIDTH, DEFAULT_INDENT),
            (MAX_BLANK_LINES, DEFAULT_BLANK_LINES),
        ])
    }

    fn format(&self, source: &str, options: &FormatOptions) -> FormatResult {
        let parsed = match parse(source) {
            Ok(parsed) => parsed,
            Err(line) => return syntax_refusal(line),
        };
        let style = print_style(options, DEFAULT_LINE_WIDTH, DEFAULT_INDENT);
        let roles = roles::of(source, &parsed.tokens, &parsed.tree);
        let kinds = kinds::of(&parsed.tokens, &roles);
        let spacing = Spacing {
            tokens: &parsed.tokens,
            kinds: &kinds,
            roles: &roles,
        };
        let max_blank = usize::try_from(integer(options, MAX_BLANK_LINES, DEFAULT_BLANK_LINES)).unwrap_or(0);
        let document = Builder::new(source, &parsed.tokens, &kinds, spacing).build(max_blank);
        let printed = DocPrinter::new(style).print(&document);
        outcome(one_final_newline(&printed), source)
    }
}
