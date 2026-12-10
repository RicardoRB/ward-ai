//! The TypeScript and JavaScript formatters, the options they declare and how those map to a print
//! style.

use super::doc_builder::DocBuilder;
use super::parse::{self, EcmaParse};
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptionType, FormatOptions, FormatResult, SourceFormatter,
};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::{DocPrinter, EndOfLine, IndentStyle, PrintStyle};

/// The longest line the printer fills before it breaks a group.
const LINE_WIDTH: &str = "line-width";
/// Whether indentation uses spaces or tabs.
const INDENT_STYLE: &str = "indent-style";
/// The spaces per indentation level.
const INDENT_WIDTH: &str = "indent-width";
/// The most blank lines kept in a run.
const MAX_BLANK_LINES: &str = "max-blank-lines";
const DEFAULT_LINE_WIDTH: i32 = 100;
const DEFAULT_INDENT_WIDTH: i32 = 2;
const DEFAULT_MAX_BLANK_LINES: i32 = 1;
const TAB: &str = "tab";
const SPACE: &str = "space";

/// Formats TypeScript in Ward style: whitespace and line breaks only, never a token.
#[derive(Debug, Clone, Copy, Default)]
pub struct TypeScriptFormatter;

/// Formats JavaScript in Ward style: whitespace and line breaks only, never a token.
#[derive(Debug, Clone, Copy, Default)]
pub struct JavaScriptFormatter;

impl SourceFormatter for TypeScriptFormatter {
    fn language(&self) -> AnalysisLanguage {
        AnalysisLanguage::TypeScript
    }

    fn options(&self) -> Vec<FormatOption> {
        declared()
    }

    fn format(&self, source: &str, options: &FormatOptions) -> FormatResult {
        format(source, options, &parse::type_script(source))
    }
}

impl SourceFormatter for JavaScriptFormatter {
    fn language(&self) -> AnalysisLanguage {
        AnalysisLanguage::JavaScript
    }

    fn options(&self) -> Vec<FormatOption> {
        declared()
    }

    fn format(&self, source: &str, options: &FormatOptions) -> FormatResult {
        format(source, options, &parse::java_script(source))
    }
}

/// The options both formatters declare, in declaration order.
fn declared() -> Vec<FormatOption> {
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
    ]
    .into_iter()
    .filter_map(Result::ok)
    .collect()
}

/// Formats a parsed source, refusing it when it has a syntax error.
fn format(source: &str, options: &FormatOptions, parse: &EcmaParse) -> FormatResult {
    if let Some(line) = parse.error_line {
        return FormatResult::Refused {
            reason: "input has a syntax error".to_owned(),
            line,
        };
    }
    let max_blank =
        usize::try_from(integer(options, MAX_BLANK_LINES, DEFAULT_MAX_BLANK_LINES)).unwrap_or(0);
    let document = DocBuilder::new(&parse.tokens, max_blank).build();
    let printed = DocPrinter::new(print_style(options)).print(&document);
    if printed == source {
        FormatResult::Unchanged
    } else {
        FormatResult::Formatted(printed)
    }
}

fn integer(options: &FormatOptions, key: &str, default: i32) -> i64 {
    i64::from(options.integer(key).unwrap_or(default))
}

/// Maps the option values to the printer's style, with line feeds.
fn print_style(options: &FormatOptions) -> PrintStyle {
    let tabs = options.get(INDENT_STYLE).is_ok_and(|style| style == TAB);
    PrintStyle {
        line_width: integer(options, LINE_WIDTH, DEFAULT_LINE_WIDTH),
        indent_style: if tabs {
            IndentStyle::Tab
        } else {
            IndentStyle::Space
        },
        indent_width: integer(options, INDENT_WIDTH, DEFAULT_INDENT_WIDTH),
        end_of_line: EndOfLine::Lf,
    }
}
