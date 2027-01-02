//! The Swift formatter.

use super::builder::Builder;
use super::source::Source;
use ward_frontend_core::infrastructure::format::options::{LINE_WIDTH, INDENT_WIDTH, MAX_BLANK_LINES, declared, one_final_newline, print_style};
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptions, FormatResult, SourceFormatter,
};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::DocPrinter;

const DEFAULT_LINE_WIDTH: i32 = 100;
const DEFAULT_INDENT_WIDTH: i32 = 4;
const DEFAULT_MAX_BLANK_LINES: i32 = 1;
/// The layout reads the source's line breaks, so it repeats until the text formats to itself.
const MAX_PASSES: usize = 4;

/// Formats Swift in Ward style. Output uses LF line endings and ends with exactly one newline.
#[derive(Debug, Clone, Copy, Default)]
pub struct SwiftFormatter;

impl SourceFormatter for SwiftFormatter {
    fn language(&self) -> AnalysisLanguage {
        AnalysisLanguage::Swift
    }

    fn options(&self) -> Vec<FormatOption> {
        declared(&[
            (LINE_WIDTH, DEFAULT_LINE_WIDTH),
            (INDENT_WIDTH, DEFAULT_INDENT_WIDTH),
            (MAX_BLANK_LINES, DEFAULT_MAX_BLANK_LINES),
        ])
    }

    fn format(&self, source: &str, options: &FormatOptions) -> FormatResult {
        // a byte order mark stays where it is: the layout is that of the text after it
        let body = source.strip_prefix('\u{feff}').unwrap_or(source);
        let mut text = layout(body, options);
        for _ in 1..MAX_PASSES {
            let next = layout(&text, options);
            if next == text {
                break;
            }
            text = next;
        }
        if text == body {
            FormatResult::Unchanged
        } else if body.len() < source.len() {
            FormatResult::Formatted(format!("\u{feff}{text}"))
        } else {
            FormatResult::Formatted(text)
        }
    }
}

fn layout(source: &str, options: &FormatOptions) -> String {
    let integer = |key: &str, default: i32| i64::from(options.integer(key).unwrap_or(default));
    let src = Source::new(source);
    let max_blank = integer(MAX_BLANK_LINES, DEFAULT_MAX_BLANK_LINES);
    let document = Builder::new(&src, usize::try_from(max_blank).unwrap_or(0)).build();
    let style = print_style(options, DEFAULT_LINE_WIDTH, DEFAULT_INDENT_WIDTH);
    let printed = DocPrinter::new(style).print(&document);
    one_final_newline(&printed)
}
