//! The TypeScript and JavaScript formatters, the options they declare and how those map to a print
//! style.

use super::doc_builder::DocBuilder;
use super::parse::{self, EcmaParse};
use ward_frontend_core::infrastructure::format::options::{INDENT_WIDTH, LINE_WIDTH, MAX_BLANK_LINES, declared, outcome, print_style};
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptions, FormatResult, SourceFormatter,
};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::DocPrinter;

const DEFAULT_LINE_WIDTH: i32 = 100;
const DEFAULT_INDENT_WIDTH: i32 = 2;
const DEFAULT_MAX_BLANK_LINES: i32 = 1;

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
        declared_options()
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
        declared_options()
    }

    fn format(&self, source: &str, options: &FormatOptions) -> FormatResult {
        format(source, options, &parse::java_script(source))
    }
}

/// The options both formatters declare, in declaration order.
fn declared_options() -> Vec<FormatOption> {
    declared(&[
        (LINE_WIDTH, DEFAULT_LINE_WIDTH),
        (INDENT_WIDTH, DEFAULT_INDENT_WIDTH),
        (MAX_BLANK_LINES, DEFAULT_MAX_BLANK_LINES),
    ])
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
    let printed = DocPrinter::new(print_style(options, DEFAULT_LINE_WIDTH, DEFAULT_INDENT_WIDTH)).print(&document);
    outcome(printed, source)
}

fn integer(options: &FormatOptions, key: &str, default: i32) -> i64 {
    i64::from(options.integer(key).unwrap_or(default))
}
