//! The rebuilt tree as the `SyntaxNode` of the analysis API.

use ward_frontend_core::infrastructure::source::{N, Src, Tok, rule_span, token_span};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The text ANTLR reports for the end-of-file token.
const EOF_TEXT: &str = "<EOF>";

/// Converts the rebuilt tree: tokens carry their text, rules their children.
pub(super) fn convert(node: &N, src: &Src) -> SyntaxNode {
    match node {
        N::Tok(token) => token_node(token, src),
        N::Rule(kind, children) => SyntaxNode {
            kind: kind.clone(),
            span: rule_span(node),
            fields: ward_analysis_api::domain::ir::Fields::default(),
            children: children.iter().map(|child| convert(child, src)).collect(),
        },
    }
}

fn token_node(token: &Tok, src: &Src) -> SyntaxNode {
    let text = if token.eof {
        EOF_TEXT
    } else {
        src.slice(token.start, token.stop)
    };
    let mut leaf = SyntaxNode::leaf(token.kind.clone(), token_span(token));
    leaf.fields.insert("text", text.to_string());
    leaf
}
