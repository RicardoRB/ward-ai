//! The adapter that reads a fragment of text with the TypeScript and JavaScript frontends.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SyntaxNode};
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};

/// The tree of `text` read as `language` (`jsx` selects TSX for TypeScript), or none when the text
/// has a syntax error. It implements `ParseFragment` of the commented-out-code check.
#[must_use]
pub fn parse_fragment(text: &str, language: AnalysisLanguage, jsx: bool) -> Option<SyntaxNode> {
    match language {
        AnalysisLanguage::JavaScript => JavaScriptFrontend::shape_text(text).ok(),
        _ => TypeScriptFrontend::shape_text(text, jsx).ok(),
    }
}
