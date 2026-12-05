//! The Swift formatter.

use super::builder::Builder;
use super::source::Source;
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptionType, FormatOptions, FormatResult, SourceFormatter,
};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::{DocPrinter, EndOfLine, IndentStyle, PrintStyle};

const LINE_WIDTH: &str = "line-width";
const INDENT_STYLE: &str = "indent-style";
const INDENT_WIDTH: &str = "indent-width";
const MAX_BLANK_LINES: &str = "max-blank-lines";
const SPACE: &str = "space";
const TAB: &str = "tab";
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
        let integer = |key: &str, default: i32| {
            FormatOption::new(key, FormatOptionType::Integer, default.to_string(), Vec::new())
        };
        let style = FormatOption::new(
            INDENT_STYLE,
            FormatOptionType::Text,
            SPACE,
            vec![SPACE.to_owned(), TAB.to_owned()],
        );
        [
            integer(LINE_WIDTH, DEFAULT_LINE_WIDTH),
            style,
            integer(INDENT_WIDTH, DEFAULT_INDENT_WIDTH),
            integer(MAX_BLANK_LINES, DEFAULT_MAX_BLANK_LINES),
        ]
        .into_iter()
        .filter_map(Result::ok)
        .collect()
    }

    fn format(&self, source: &str, options: &FormatOptions) -> FormatResult {
        let mut text = layout(source, options);
        for _ in 1..MAX_PASSES {
            let next = layout(&text, options);
            if next == text {
                break;
            }
            text = next;
        }
        if text == source {
            FormatResult::Unchanged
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
    let style = PrintStyle {
        line_width: integer(LINE_WIDTH, DEFAULT_LINE_WIDTH),
        indent_style: if options.get(INDENT_STYLE).is_ok_and(|s| s == TAB) {
            IndentStyle::Tab
        } else {
            IndentStyle::Space
        },
        indent_width: integer(INDENT_WIDTH, DEFAULT_INDENT_WIDTH),
        end_of_line: EndOfLine::Lf,
    };
    let printed = DocPrinter::new(style).print(&document);
    let body = printed.trim_end_matches('\n');
    if body.is_empty() {
        String::new()
    } else {
        format!("{body}\n")
    }
}
