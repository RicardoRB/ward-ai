//! The Python formatter.

use super::blank_lines;
use super::chunk::Chunk;
use super::chunker::Chunker;
use super::entries;
use super::tokens::shape;
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptionType, FormatOptions, FormatResult, SourceFormatter,
};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::{DocPrinter, EndOfLine, IndentStyle, PrintStyle};

const INDENT_WIDTH: &str = "indent-width";
const INDENT_STYLE: &str = "indent-style";
const LINE_WIDTH: &str = "line-width";
const MAX_BLANK_LINES: &str = "max-blank-lines";
const DEFAULT_INDENT_WIDTH: i32 = 4;
const DEFAULT_LINE_WIDTH: i32 = 100;
const DEFAULT_MAX_BLANK_LINES: i32 = 2;
const SPACE: &str = "space";
const TAB: &str = "tab";

/// Formats Python in Ward style. Indentation follows the lexer's blocks, long lines break only
/// inside brackets, and every token, comment and backslash continuation is kept as written.
#[derive(Debug, Clone, Copy, Default)]
pub struct PythonFormatter;

impl SourceFormatter for PythonFormatter {
    fn language(&self) -> AnalysisLanguage {
        AnalysisLanguage::Python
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
            integer(INDENT_WIDTH, DEFAULT_INDENT_WIDTH),
            style,
            integer(LINE_WIDTH, DEFAULT_LINE_WIDTH),
            integer(MAX_BLANK_LINES, DEFAULT_MAX_BLANK_LINES),
        ]
        .into_iter()
        .filter_map(Result::ok)
        .collect()
    }

    fn format(&self, source: &str, options: &FormatOptions) -> FormatResult {
        let parsed = match shape(source) {
            Ok(parsed) => parsed,
            Err(line) => {
                return FormatResult::Refused {
                    reason: "syntax error".to_owned(),
                    line,
                };
            }
        };
        let settings = Settings::read(options);
        let units: Vec<u16> = source.encode_utf16().collect();
        let entries = entries::of(&units, &parsed.tokens);
        let indent_unit = settings.indent_unit();
        let chunks = Chunker::new(source, &units, &indent_unit, settings.max_blank).run(&entries);
        let chunks = blank_lines::apply(chunks, settings.max_blank);
        let formatted = render(&chunks, &DocPrinter::new(settings.style()));
        if formatted == source {
            FormatResult::Unchanged
        } else {
            FormatResult::Formatted(formatted)
        }
    }
}

/// The option values a run uses.
struct Settings {
    tabs: bool,
    indent_width: usize,
    line_width: i64,
    max_blank: usize,
}

impl Settings {
    fn read(options: &FormatOptions) -> Self {
        let integer = |key: &str, default: i32| i64::from(options.integer(key).unwrap_or(default));
        Self {
            tabs: options.get(INDENT_STYLE).is_ok_and(|style| style == TAB),
            indent_width: usize::try_from(integer(INDENT_WIDTH, DEFAULT_INDENT_WIDTH)).unwrap_or(0),
            line_width: integer(LINE_WIDTH, DEFAULT_LINE_WIDTH),
            max_blank: usize::try_from(integer(MAX_BLANK_LINES, DEFAULT_MAX_BLANK_LINES))
                .unwrap_or(0),
        }
    }

    fn indent_unit(&self) -> String {
        if self.tabs {
            "\t".to_owned()
        } else {
            " ".repeat(self.indent_width)
        }
    }

    fn style(&self) -> PrintStyle {
        PrintStyle {
            line_width: self.line_width,
            indent_style: if self.tabs {
                IndentStyle::Tab
            } else {
                IndentStyle::Space
            },
            indent_width: i64::try_from(self.indent_width).unwrap_or(i64::MAX),
            end_of_line: EndOfLine::Lf,
        }
    }
}

fn render(chunks: &[Chunk], printer: &DocPrinter) -> String {
    let mut out = String::new();
    for chunk in chunks {
        match chunk {
            Chunk::Blank(count) => out.push_str(&"\n".repeat(*count)),
            Chunk::Code(code) => {
                out.push_str(&printer.print(&code.doc));
                out.push('\n');
            }
            Chunk::Comment(text) => {
                out.push_str(text);
                out.push('\n');
            }
        }
    }
    out
}
