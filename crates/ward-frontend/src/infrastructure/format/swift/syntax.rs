//! Parses Swift source for the formatter's safety checks, as `SwiftFormatSyntax` does: tokens are
//! the lexer's tokens without whitespace, comments typed `comment`, and rules carry their grammar
//! names.

use crate::infrastructure::swift::format_view;
use ward_analysis_api::domain::format::{FormatRule, FormatSyntax, FormatSyntaxTree, FormatToken};

/// The parser the safety checks run on a Swift source.
#[derive(Debug, Clone, Copy, Default)]
pub struct SwiftFormatSyntax;

impl FormatSyntax for SwiftFormatSyntax {
    fn parse(&self, source: &str) -> FormatSyntaxTree {
        let view = format_view(source);
        FormatSyntaxTree {
            error_line: view.error_line,
            tokens: view
                .tokens
                .into_iter()
                .map(|(token_type, text, line)| FormatToken { token_type, text, line })
                .collect(),
            rules: view.rules.into_iter().map(|(kind, line)| FormatRule { kind, line }).collect(),
        }
    }
}
