//! The Rust formatter.

use super::builder::Builder;
use super::parse::parse;
use super::spacing::Spacing;
use super::{kinds, roles};
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptionType, FormatOptions, FormatResult, SourceFormatter,
};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::{DocPrinter, EndOfLine, IndentStyle, PrintStyle};

const LINE_WIDTH: &str = "line-width";
const INDENT_STYLE: &str = "indent-style";
const INDENT_WIDTH: &str = "indent-width";
const MAX_BLANK_LINES: &str = "max-blank-lines";
const TAB: &str = "tab";
const SPACE: &str = "space";
const DEFAULT_LINE_WIDTH: i32 = 100;
const DEFAULT_INDENT: i32 = 4;
const DEFAULT_BLANK_LINES: i32 = 1;
const SYNTAX_REASON: &str = "syntax error";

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
        let style = PrintStyle {
            line_width: integer(LINE_WIDTH, DEFAULT_LINE_WIDTH),
            indent_style: if options.get(INDENT_STYLE).is_ok_and(|s| s == TAB) {
                IndentStyle::Tab
            } else {
                IndentStyle::Space
            },
            indent_width: integer(INDENT_WIDTH, DEFAULT_INDENT),
            end_of_line: EndOfLine::Lf,
        };
        let roles = roles::of(source, &parsed.tokens, &parsed.tree);
        let kinds = kinds::of(&parsed.tokens, &roles);
        let spacing = Spacing {
            tokens: &parsed.tokens,
            kinds: &kinds,
            roles: &roles,
        };
        let max_blank = usize::try_from(integer(MAX_BLANK_LINES, DEFAULT_BLANK_LINES)).unwrap_or(0);
        let document = Builder::new(source, &parsed.tokens, &kinds, spacing).build(max_blank);
        let printed = DocPrinter::new(style).print(&document);
        let body = printed.trim_end_matches('\n');
        let text = if body.is_empty() {
            String::new()
        } else {
            format!("{body}\n")
        };
        if text == source {
            FormatResult::Unchanged
        } else {
            FormatResult::Formatted(text)
        }
    }
}
