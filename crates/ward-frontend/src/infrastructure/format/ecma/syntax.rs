//! Parses TypeScript and JavaScript for the formatting safety checks.

use super::parse;
use ward_analysis_api::domain::format::{FormatSyntax, FormatSyntaxTree};

/// Parses TypeScript for the formatting safety checks.
#[derive(Debug, Clone, Copy, Default)]
pub struct TypeScriptFormatSyntax;

/// Parses JavaScript for the formatting safety checks.
#[derive(Debug, Clone, Copy, Default)]
pub struct JavaScriptFormatSyntax;

impl FormatSyntax for TypeScriptFormatSyntax {
    fn parse(&self, source: &str) -> FormatSyntaxTree {
        parse::type_script(source).to_syntax_tree()
    }
}

impl FormatSyntax for JavaScriptFormatSyntax {
    fn parse(&self, source: &str) -> FormatSyntaxTree {
        parse::java_script(source).to_syntax_tree()
    }
}
