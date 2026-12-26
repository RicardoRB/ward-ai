//! The one syntax finding a file with syntax errors gets, and the parse result built around it.

use tree_sitter::Node;
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, FindingDetail, Span, SyntaxNode,
};
use ward_analysis_api::domain::port::ParseResult;

/// The 1-based line and code-point column of the byte `at` of `text`.
pub(crate) fn position_at(text: &str, at: usize) -> (usize, usize) {
    let before = text.get(..at).unwrap_or(text);
    let line = before.rsplit('\n').next().unwrap_or_default();
    (before.matches('\n').count() + 1, line.chars().count() + 1)
}

/// The rule id of every syntax finding.
const SYNTAX_RULE_ID: &str = "syntax";

/// The message of the one finding a file with syntax errors gets.
const SYNTAX_MESSAGE: &str = "syntax error";

/// The 1-based line and code-point column of the start of `node` in `text`.
pub(crate) fn position(node: Node, text: &str) -> (usize, usize) {
    let start = node.start_position();
    let line = text.split('\n').nth(start.row).unwrap_or("");
    let before = line.get(..start.column.min(line.len())).unwrap_or("");
    (start.row + 1, before.chars().count() + 1)
}

fn syntax_finding(path: &str, line: usize, column: usize) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: SYNTAX_RULE_ID.to_string(),
        severity: AnalysisSeverity::Error,
        message: SYNTAX_MESSAGE.to_string(),
    };
    AnalysisFinding::new(detail, Some(path.to_string()), Some((line, column))).ok()
}

/// The result of a parse: the shaped tree, or an empty tree of kind `root` and the syntax finding
/// at the place of the first error.
pub(crate) fn parse_result(
    path: &str,
    root: &'static str,
    shaped: Result<SyntaxNode, (usize, usize)>,
) -> ParseResult {
    match shaped {
        Ok(tree) => ParseResult {
            tree,
            diagnostics: Vec::new(),
        },
        Err((line, column)) => ParseResult {
            tree: SyntaxNode::leaf(root, Span::NOWHERE),
            diagnostics: syntax_finding(path, line, column).into_iter().collect(),
        },
    }
}
