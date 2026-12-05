//! The C# formatter and the parser its safety checks run.

use super::layout::Layout;
use super::parse::parse;
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptionType, FormatOptions, FormatResult, FormatSyntax, FormatSyntaxTree,
    FormatToken, SourceFormatter,
};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::{DocPrinter, EndOfLine, IndentStyle, PrintStyle};

const INDENT_STYLE: &str = "indent-style";
const INDENT_WIDTH: &str = "indent-width";
const SPACE: &str = "space";
const TAB: &str = "tab";
const DEFAULT_INDENT: i32 = 4;
/// Lines are never broken for width, so the printer's width only has to be out of reach.
const UNUSED_LINE_WIDTH: i64 = 10_000;

/// Formats C# source: line breaks, indentation and spaces only, as `dotnet format whitespace` at
/// its defaults does. It refuses a source with a syntax error or a false conditional branch.
#[derive(Debug, Clone, Copy, Default)]
pub struct CSharpFormatter;

impl SourceFormatter for CSharpFormatter {
    fn language(&self) -> AnalysisLanguage {
        AnalysisLanguage::CSharp
    }

    fn options(&self) -> Vec<FormatOption> {
        [
            FormatOption::new(
                INDENT_STYLE,
                FormatOptionType::Text,
                SPACE,
                vec![SPACE.to_owned(), TAB.to_owned()],
            ),
            FormatOption::new(
                INDENT_WIDTH,
                FormatOptionType::Integer,
                DEFAULT_INDENT.to_string(),
                Vec::new(),
            ),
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
                    reason: "input has a syntax error".to_owned(),
                    line,
                };
            }
        };
        if let Some(skipped) = parsed.items.iter().find(|item| item.skipped) {
            return FormatResult::Refused {
                reason: "a false conditional-compilation branch hides code from the formatter"
                    .to_owned(),
                line: skipped.line,
            };
        }
        let tab = options.get(INDENT_STYLE).is_ok_and(|s| s.eq_ignore_ascii_case(TAB));
        let style = PrintStyle {
            line_width: UNUSED_LINE_WIDTH,
            indent_style: if tab { IndentStyle::Tab } else { IndentStyle::Space },
            indent_width: i64::from(options.integer(INDENT_WIDTH).unwrap_or(DEFAULT_INDENT)),
            end_of_line: EndOfLine::Lf,
        };
        let printed = DocPrinter::new(style).print(&Layout::new(&parsed.items, source).build());
        if printed == source {
            FormatResult::Unchanged
        } else {
            FormatResult::Formatted(printed)
        }
    }
}

/// Parses C# for the format safety checks: tokens with comments typed `comment`, rule kinds and
/// the first syntax error.
#[derive(Debug, Clone, Copy, Default)]
pub struct CSharpFormatSyntax;

impl FormatSyntax for CSharpFormatSyntax {
    fn parse(&self, source: &str) -> FormatSyntaxTree {
        match parse(source) {
            Ok(parsed) => FormatSyntaxTree {
                error_line: None,
                tokens: parsed
                    .items
                    .iter()
                    .map(|item| FormatToken {
                        token_type: item.kind.clone(),
                        text: item.text.clone(),
                        line: item.line,
                    })
                    .collect(),
                rules: parsed.rules,
            },
            Err(line) => FormatSyntaxTree {
                error_line: Some(line),
                ..FormatSyntaxTree::default()
            },
        }
    }
}
