//! What the formatters share: the options every one of them declares, the print style those options
//! give, and the result of comparing the printed text with the source.

use ward_analysis_api::domain::format::{
    FormatOption, FormatOptionType, FormatOptions, FormatResult,
};
use ward_analysis_engine::domain::format::{EndOfLine, IndentStyle, PrintStyle};

pub(super) const LINE_WIDTH: &str = "line-width";
pub(super) const INDENT_STYLE: &str = "indent-style";
pub(super) const INDENT_WIDTH: &str = "indent-width";
pub(super) const MAX_BLANK_LINES: &str = "max-blank-lines";
pub(super) const TAB: &str = "tab";
pub(super) const SPACE: &str = "space";

/// The options of a formatter in declaration order: the integer options with their defaults, and
/// the indent style after the first of them.
pub(super) fn declared(integers: &[(&str, i32)]) -> Vec<FormatOption> {
    let integer = |&(key, default): &(&str, i32)| {
        FormatOption::new(key, FormatOptionType::Integer, default.to_string(), Vec::new())
    };
    let style = FormatOption::new(
        INDENT_STYLE,
        FormatOptionType::Text,
        SPACE,
        vec![SPACE.to_owned(), TAB.to_owned()],
    );
    let (first, rest) = integers.split_at(1.min(integers.len()));
    first
        .iter()
        .map(integer)
        .chain(std::iter::once(style))
        .chain(rest.iter().map(integer))
        .filter_map(Result::ok)
        .collect()
}

/// The printer's style for the option values, with line feeds.
pub(super) fn print_style(options: &FormatOptions, line_width: i32, indent_width: i32) -> PrintStyle {
    PrintStyle {
        line_width: integer(options, LINE_WIDTH, line_width),
        indent_style: if options.get(INDENT_STYLE).is_ok_and(|s| s == TAB) {
            IndentStyle::Tab
        } else {
            IndentStyle::Space
        },
        indent_width: integer(options, INDENT_WIDTH, indent_width),
        end_of_line: EndOfLine::Lf,
    }
}

/// The value of an integer option, or `default` when it is not set.
pub(super) fn integer(options: &FormatOptions, key: &str, default: i32) -> i64 {
    i64::from(options.integer(key).unwrap_or(default))
}

/// The refusal of a source with a syntax error at `line`.
pub(super) fn syntax_refusal(line: usize) -> FormatResult {
    FormatResult::Refused {
        reason: "syntax error".to_owned(),
        line,
    }
}

/// The printed text without its trailing line feeds, then one line feed; empty for an empty text.
pub(super) fn one_final_newline(printed: &str) -> String {
    let body = printed.trim_end_matches('\n');
    if body.is_empty() {
        String::new()
    } else {
        format!("{body}\n")
    }
}

/// `Unchanged` when the formatted text is the source, else the formatted text.
pub(super) fn outcome(formatted: String, source: &str) -> FormatResult {
    if formatted == source {
        FormatResult::Unchanged
    } else {
        FormatResult::Formatted(formatted)
    }
}
