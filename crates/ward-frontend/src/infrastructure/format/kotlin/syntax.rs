//! Parses Kotlin for the format safety checks: tokens, rule kinds and the first syntax error.

use crate::infrastructure::kotlin::format_parse::KotlinParse;
use ward_analysis_api::domain::format::{FormatRule, FormatSyntax, FormatSyntaxTree, FormatToken};

/// The parser the safety checks run on a Kotlin source.
#[derive(Debug, Clone, Copy, Default)]
pub struct KotlinFormatSyntax;

impl FormatSyntax for KotlinFormatSyntax {
    fn parse(&self, source: &str) -> FormatSyntaxTree {
        let parse = KotlinParse::of(source);
        FormatSyntaxTree {
            error_line: parse.error_line,
            tokens: parse
                .items
                .iter()
                .map(|item| FormatToken {
                    token_type: item.name.to_owned(),
                    text: parse.text(item),
                    line: item.line,
                })
                .collect(),
            rules: parse
                .rules
                .iter()
                .map(|(kind, line)| FormatRule {
                    kind: (*kind).to_owned(),
                    line: *line,
                })
                .collect(),
        }
    }
}
