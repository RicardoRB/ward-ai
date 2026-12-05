//! The Kotlin `SourceFormatter`: parse, lay out, print.

use super::layout::Layout;
use crate::infrastructure::kotlin::format_parse::KotlinParse;
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptionType, FormatOptions, FormatResult, SourceFormatter,
};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::{DocPrinter, EndOfLine, IndentStyle, PrintStyle};

const LINE_WIDTH: &str = "line-width";
const INDENT_STYLE: &str = "indent-style";
const INDENT_WIDTH: &str = "indent-width";
const MAX_BLANK_LINES: &str = "max-blank-lines";
const CONTINUATION_INDENT: &str = "continuation-indent-size";
const DEFAULT_LINE_WIDTH: i32 = 100;
const DEFAULT_INDENT_WIDTH: i32 = 4;
const DEFAULT_MAX_BLANK_LINES: i32 = 1;
const DEFAULT_CONTINUATION: i32 = 8;
const SPACE: &str = "space";
const TAB: &str = "tab";

/// Formats Kotlin in Ward's style: four-space indentation, eight-column continuation for argument
/// and parameter lists, braces on the same line, and whitespace only. Ward's style is not ktlint's.
#[derive(Debug, Clone, Copy, Default)]
pub struct KotlinFormatter;

impl SourceFormatter for KotlinFormatter {
    fn language(&self) -> AnalysisLanguage {
        AnalysisLanguage::Kotlin
    }

    fn options(&self) -> Vec<FormatOption> {
        let integer = |key: &str, default: i32| {
            FormatOption::new(
                key,
                FormatOptionType::Integer,
                default.to_string(),
                Vec::new(),
            )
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
            integer(CONTINUATION_INDENT, DEFAULT_CONTINUATION),
        ]
        .into_iter()
        .filter_map(Result::ok)
        .collect()
    }

    fn format(&self, source: &str, options: &FormatOptions) -> FormatResult {
        let parse = KotlinParse::of(source);
        if let Some(line) = parse.error_line {
            return FormatResult::Refused {
                reason: "input has a syntax error".to_owned(),
                line,
            };
        }
        let integer = |key: &str, default: i32| options.integer(key).unwrap_or(default);
        let indent_width = integer(INDENT_WIDTH, DEFAULT_INDENT_WIDTH);
        let levels =
            (integer(CONTINUATION_INDENT, DEFAULT_CONTINUATION) / indent_width.max(1)).max(1);
        let max_blank =
            usize::try_from(integer(MAX_BLANK_LINES, DEFAULT_MAX_BLANK_LINES)).unwrap_or(0);
        let document = Layout::new(&parse, max_blank, usize::try_from(levels).unwrap_or(1)).build();
        let tabs = options
            .get(INDENT_STYLE)
            .is_ok_and(|style| style.to_lowercase() == TAB);
        let style = PrintStyle {
            line_width: i64::from(integer(LINE_WIDTH, DEFAULT_LINE_WIDTH)),
            indent_style: if tabs {
                IndentStyle::Tab
            } else {
                IndentStyle::Space
            },
            indent_width: i64::from(indent_width),
            end_of_line: EndOfLine::Lf,
        };
        let printed = DocPrinter::new(style).print(&document);
        if printed == source {
            FormatResult::Unchanged
        } else {
            FormatResult::Formatted(printed)
        }
    }
}
