//! Parses Python source for the formatter's safety checks. Its tokens are the lexer's tokens with
//! comments and the structural markers; a line break is always `\n`, so only the layout differs
//! between a source and its formatted text.

use super::entries::{self, Entry, Kind};
use super::tokens::{Shape, shape};
use ward_analysis_api::domain::format::{FormatRule, FormatSyntax, FormatSyntaxTree, FormatToken};

/// The parser the safety checks run on a Python source.
#[derive(Debug, Clone, Copy, Default)]
pub struct PythonFormatSyntax;

impl FormatSyntax for PythonFormatSyntax {
    fn parse(&self, source: &str) -> FormatSyntaxTree {
        match shape(source) {
            Ok(shape) => tree(source, &shape),
            Err(line) => FormatSyntaxTree {
                error_line: Some(line),
                ..FormatSyntaxTree::default()
            },
        }
    }
}

fn tree(source: &str, shape: &Shape) -> FormatSyntaxTree {
    let units: Vec<u16> = source.encode_utf16().collect();
    let entries = entries::of(&units, &shape.tokens);
    FormatSyntaxTree {
        error_line: None,
        tokens: format_tokens(&entries),
        rules: shape
            .rules
            .iter()
            .map(|rule| FormatRule {
                kind: rule.kind.clone(),
                line: rule.line,
            })
            .collect(),
    }
}

fn format_tokens(entries: &[Entry]) -> Vec<FormatToken> {
    let trailing = trailing_run(entries);
    entries
        .iter()
        .enumerate()
        .filter(|(index, entry)| *index < trailing || !entry.is_line_break())
        .map(|(_, entry)| FormatToken {
            token_type: entry.type_name().to_owned(),
            text: entry.text.clone(),
            line: entry.line,
        })
        .collect()
}

/// Finds where the line breaks and dedents that end the source start. The lexer emits one line
/// break when the text ends with a line break and one more for each blank line after it, so the
/// line breaks of that run are left out, and a source has the same tokens with or without a final
/// line break or blank lines at its end.
fn trailing_run(entries: &[Entry]) -> usize {
    entries
        .iter()
        .rposition(|entry| entry.kind != Kind::Dedent && !entry.is_line_break())
        .map_or(0, |last| last + 1)
}
