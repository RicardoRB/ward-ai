//! The Java formatter.

use super::builder::Builder;
use super::parse::parse;
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptionType, FormatOptions, FormatResult, SourceFormatter,
};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::{DocPrinter, EndOfLine, IndentStyle, PrintStyle};

const LINE_WIDTH: &str = "line-width";
const INDENT_STYLE: &str = "indent-style";
const INDENT_WIDTH: &str = "indent-width";
const CONTINUATION_INDENT_SIZE: &str = "continuation-indent-size";
const MAX_BLANK_LINES: &str = "max-blank-lines";
const TAB: &str = "tab";
const SPACE: &str = "space";
const DEFAULT_LINE_WIDTH: i32 = 100;
const DEFAULT_INDENT: i32 = 4;
const DEFAULT_CONTINUATION: i32 = 8;
const DEFAULT_BLANK_LINES: i32 = 1;
const SYNTAX_REASON: &str = "syntax error";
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
            integer(INDENT_WIDTH, DEFAULT_INDENT),
            integer(CONTINUATION_INDENT_SIZE, DEFAULT_CONTINUATION),
            integer(MAX_BLANK_LINES, DEFAULT_BLANK_LINES),
        ]
        .into_iter()
        .filter_map(Result::ok)
        .collect()
    }

    fn format(&self, source: &str, options: &FormatOptions) -> FormatResult {
        let parsed = match parse(source) {
            Ok(parsed) => parsed,
            Err(line) => {
                return FormatResult::Refused {
                    reason: SYNTAX_REASON.to_owned(),
                    line,
                };
            }
        };
        let integer = |key: &str, default: i32| i64::from(options.integer(key).unwrap_or(default));
        let indent = integer(INDENT_WIDTH, DEFAULT_INDENT);
        let style = PrintStyle {
            line_width: integer(LINE_WIDTH, DEFAULT_LINE_WIDTH),
            indent_style: if options.get(INDENT_STYLE).is_ok_and(|s| s == TAB) {
                IndentStyle::Tab
            } else {
                IndentStyle::Space
            },
            indent_width: indent,
            end_of_line: EndOfLine::Lf,
        };
        let levels = integer(CONTINUATION_INDENT_SIZE, DEFAULT_CONTINUATION)
            .checked_div(indent)
            .unwrap_or(0);
        let max_blank = integer(MAX_BLANK_LINES, DEFAULT_BLANK_LINES);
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
        let printed = DocPrinter::new(style).print(&document);
        if printed == source {
            FormatResult::Unchanged
        } else {
            FormatResult::Formatted(printed)
        }
    }
}
