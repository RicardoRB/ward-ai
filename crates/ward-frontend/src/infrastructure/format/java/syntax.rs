//! Parses Java source for the formatter's safety checks. Its tokens are the lexer's tokens with
//! comments typed `comment`; a line break is always `\n`, so only the layout differs between a
//! source and its formatted text.

use super::parse::parse;
use ward_analysis_api::domain::format::{FormatSyntax, FormatSyntaxTree, FormatToken};

/// The parser the safety checks run on a Java source.
#[derive(Debug, Clone, Copy, Default)]
pub struct JavaFormatSyntax;

impl FormatSyntax for JavaFormatSyntax {
    fn parse(&self, source: &str) -> FormatSyntaxTree {
        match parse(source) {
            Ok(parsed) => FormatSyntaxTree {
                error_line: None,
                tokens: parsed
                    .atoms
                    .iter()
                    .map(|atom| FormatToken {
                        token_type: atom.kind.clone(),
                        text: atom.text.clone(),
                        line: atom.line,
                    })
                    .collect(),
                rules: parsed.facts.rules,
            },
            Err(line) => FormatSyntaxTree {
                error_line: Some(line),
                ..FormatSyntaxTree::default()
            },
        }
    }
}
