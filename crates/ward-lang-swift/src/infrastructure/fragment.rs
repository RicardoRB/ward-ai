//! The adapter that reads a fragment of text with the Swift frontend.
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_frontend::infrastructure::swift::SwiftFrontend;

/// The tree of `text` read as a Swift program, or none when it has a syntax error. It implements
/// `ParseFragment` of the commented-out-code check.
#[must_use]
pub fn parse_fragment(text: &str) -> Option<SyntaxNode> {
    SwiftFrontend::tree(text).ok()
}
