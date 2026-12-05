//! Parses Rust source for the formatter's safety checks: the tokens with comments typed
//! `comment`, the rule kinds in pre-order and the first syntax error.

use super::parse::{parse, rules};
use ward_analysis_api::domain::format::{FormatSyntax, FormatSyntaxTree, FormatToken};

/// The parser the safety checks run on a Rust source.
#[derive(Debug, Clone, Copy, Default)]
pub struct RustFormatSyntax;

impl FormatSyntax for RustFormatSyntax {
    fn parse(&self, source: &str) -> FormatSyntaxTree {
        match parse(source) {
            Ok(parsed) => FormatSyntaxTree {
                error_line: None,
                tokens: parsed
                    .tokens
                    .iter()
                    .map(|token| FormatToken {
                        token_type: token.kind.clone(),
                        text: token.text.clone(),
                        line: token.line,
                    })
                    .collect(),
                rules: rules(&parsed.tree),
            },
            Err(line) => FormatSyntaxTree {
                error_line: Some(line),
                ..FormatSyntaxTree::default()
            },
        }
    }
}
