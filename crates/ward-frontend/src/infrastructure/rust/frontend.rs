//! The Rust `LanguageFrontend`: parse with tree-sitter, shape the tree, report a broken file once.

use super::builder::B;
use super::lexer::{Lexeme, PUNCTUATION, lex};
use super::recovery::{Parsed, parse};
use crate::infrastructure::java::node::{Comment, comment, convert, place};
use crate::infrastructure::source::{Budget, Shaped, Src, counted};
use tree_sitter::Node;
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, FindingDetail, SourceUnit, Span, SyntaxNode,
};
use ward_analysis_api::domain::port::{LanguageFrontend, NodeCount, ParseResult};

/// The rule id of every syntax finding.
pub const SYNTAX_RULE_ID: &str = "syntax";

const SYNTAX_MESSAGE: &str = "syntax error";

/// Parses Rust with tree-sitter-rust and rebuilds the `RustParser.g4` tree.
///
/// A file whose tree-sitter tree has an `ERROR` or `MISSING` node gets one syntax finding and an
/// empty tree, so no rule runs on it.
#[derive(Debug, Clone, Copy, Default)]
pub struct RustFrontend;

impl RustFrontend {
    /// The shaped tree of `text`, or the place of the first syntax error.
    ///
    /// # Errors
    /// Returns the 1-based line and column of the first `ERROR` or `MISSING` node.
    pub fn shape_text(text: &str) -> Result<SyntaxNode, (usize, usize)> {
        let shaped = Self::shape_within(text, u64::MAX, false)?;
        Ok(shaped.0.unwrap_or_else(|| SyntaxNode::leaf("crate", Span::NOWHERE)))
    }

    /// The shaped tree of `text`, or none when it has more than `max_nodes` nodes: the builder
    /// stops there and drops what it built.
    fn shape_within(text: &str, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
        let Parsed { tree, hidden, failure } = parse(text).ok_or((1, 1))?;
        let root = tree.root_node();
        if root.has_error() {
            return Err(byte_position(text, failure));
        }
        let lexed = lex(text);
        let src = Src::within(text, Budget::of(max_nodes, counting));
        if let Some(at) = split_token(root, &lexed.tokens) {
            return Err(byte_position(text, at));
        }
        let b = B::hiding(&src, lexed.tokens, text, &hidden).map_err(|at| byte_position(text, at))?;
        let shaped = b.crate_(root);
        if let Some(at) = b.unplaced_attribute() {
            return Err(byte_position(text, at));
        }
        let comments: Vec<Comment> = lexed
            .comments
            .iter()
            .map(|&(s, e)| comment(&src, s, e))
            .collect();
        src.budget.spend(comments.len() as u64);
        let placed = place(shaped, &mut comments.into_iter(), &mut None);
        drop(tree);
        if counting || src.budget.exceeded() {
            return Ok((None, src.budget.made()));
        }
        Ok((Some(convert(&placed, &src)), src.budget.made()))
    }
}

/// One token of the formatter: code on the default channel, or a comment (a shebang included).
pub(crate) struct FormatLexeme {
    /// The ANTLR display name of a code token, or `comment`.
    pub(crate) kind: String,
    /// The byte range in the source.
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// The shaped tree of `text` with its code tokens and comments in source order, for the
/// formatter, or the place of the first syntax error.
pub(crate) fn format_parse(text: &str) -> Result<(SyntaxNode, Vec<FormatLexeme>), (usize, usize)> {
    let tree = RustFrontend::shape_text(text)?;
    let lexed = lex(text);
    let mut tokens: Vec<FormatLexeme> = lexed
        .tokens
        .into_iter()
        .map(|t| FormatLexeme {
            kind: t.kind,
            start: t.start,
            end: t.end,
        })
        .chain(lexed.comments.iter().map(|&(start, end)| FormatLexeme {
            kind: "comment".to_owned(),
            start,
            end,
        }))
        .collect();
    tokens.sort_by_key(|t| t.start);
    Ok((tree, tokens))
}

/// The start of the first punctuation token that a tree-sitter leaf starts or ends inside, as
/// `>` in `Vec<u8>=x` where `RustLexer.g4` reads `>=`: `RustParser.g4` then has no alternative,
/// so 0.12.x reports a syntax error there.
/// `&&` and `||` the grammar splits itself; tree-sitter reads `..=x` as `..` and `=x`, which the
/// shape pass joins again.
const SPLIT_BY_GRAMMAR: [&str; 3] = ["&&", "||", "..="];

fn split_token(root: Node, tokens: &[Lexeme]) -> Option<usize> {
    let mut cursor = root.walk();
    let mut pending = vec![root];
    let mut found: Option<usize> = None;
    while let Some(node) = pending.pop() {
        if node.child_count() == 0 {
            for boundary in [node.start_byte(), node.end_byte()] {
                if let Some(token) = inside(tokens, boundary) {
                    found = Some(found.map_or(token.start, |f| f.min(token.start)));
                }
            }
        }
        pending.extend(node.children(&mut cursor));
    }
    found
}

fn inside(tokens: &[Lexeme], byte: usize) -> Option<&Lexeme> {
    let at = tokens.partition_point(|t| t.start < byte).checked_sub(1)?;
    let token = &tokens[at];
    let punctuation = token
        .kind
        .strip_prefix('\'')
        .and_then(|k| k.strip_suffix('\''))
        .is_some_and(|k| PUNCTUATION.contains(&k) && !SPLIT_BY_GRAMMAR.contains(&k));
    (punctuation && token.start < byte && byte < token.end).then_some(token)
}

fn byte_position(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..at.min(text.len())];
    let line_start = before.rfind('\n').map_or(0, |n| n + 1);
    (before.matches('\n').count() + 1, before[line_start..].chars().count() + 1)
}

impl LanguageFrontend for RustFrontend {
    fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> NodeCount {
        counted(Self::shape_within(unit.text(), max_nodes, true), max_nodes)
    }

    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        match Self::shape_text(unit.text()) {
            Ok(tree) => ParseResult {
                tree,
                diagnostics: Vec::new(),
            },
            Err((line, column)) => ParseResult {
                tree: SyntaxNode::leaf("crate", Span::NOWHERE),
                diagnostics: syntax_finding(unit.path(), line, column)
                    .into_iter()
                    .collect(),
            },
        }
    }
}

fn syntax_finding(path: &str, line: usize, column: usize) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: SYNTAX_RULE_ID.to_string(),
        severity: AnalysisSeverity::Error,
        message: SYNTAX_MESSAGE.to_string(),
    };
    AnalysisFinding::new(detail, Some(path.to_string()), Some((line, column))).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;

    const LIMIT: u64 = 100;

    fn dense() -> String {
        format!("fn main() {{ {} }}", "let x = [1, 2]; /* c */ // d\n println!(\"{}\", f(1));\n".repeat(300))
    }

    fn unit(text: &str) -> SourceUnit {
        SourceUnit::new("dense.rs", AnalysisLanguage::Rust, text).expect("unit")
    }

    #[test]
    fn the_builder_stops_making_nodes_at_the_limit_of_a_dense_file() {
        let text = dense();
        let all = RustFrontend::shape_text(&text).expect("shapes").node_count();
        let (tree, built) = RustFrontend::shape_within(&text, LIMIT, false).expect("shapes");
        assert!(all > 10 * LIMIT, "the file is dense: {all} nodes");
        assert!(tree.is_none());
        assert!(built > LIMIT && built <= LIMIT + 20, "the count stopped at {built}");
    }

    #[test]
    fn a_file_within_the_limit_is_counted_exactly_and_one_over_it_is_over() {
        let text = dense();
        let all = RustFrontend::shape_text(&text).expect("shapes").node_count();
        assert_eq!(RustFrontend.count_nodes(&unit(&text), all), NodeCount::Within(all));
        assert_eq!(RustFrontend.count_nodes(&unit(&text), all - 1), NodeCount::Over);
    }
}
