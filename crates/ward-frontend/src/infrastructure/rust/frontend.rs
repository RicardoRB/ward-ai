//! The Rust `LanguageFrontend`: parse with tree-sitter, shape the tree, report a broken file once.

use super::builder::B;
use super::lexer::{Lexeme, PUNCTUATION, lex};
use crate::infrastructure::java::node::{Comment, comment, convert, place};
use crate::infrastructure::source::{Budget, Shaped, Src, counted};
use tree_sitter::{Node, Parser, Tree};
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
        let tree = parse(text).ok_or((1, 1))?;
        let root = tree.root_node();
        if root.has_error() {
            return Err(first_error(root).map_or((1, 1), |n| position(n, text)));
        }
        let src = Src::within(text, Budget::of(max_nodes, counting));
        let lexed = lex(text);
        if let Some(at) = split_token(root, &lexed.tokens) {
            return Err(byte_position(text, at));
        }
        let b = B {
            src: &src,
            toks: lexed.tokens,
        };
        let shaped = b.crate_(root);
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

/// The tree-sitter tree of `text`; a `safe` item qualifier of an extern block (Rust 2024), which
/// tree-sitter-rust 0.24 does not know, is read as blank when the plain parse fails.
fn parse(text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .ok()?;
    // tree-sitter lexers stop at a NUL byte; U+0001 lexes the same inside strings and comments.
    let parsed = text.replace('\0', "\u{1}");
    let tree = parser.parse(&parsed, None)?;
    if !tree.root_node().has_error() {
        return Some(tree);
    }
    let blanked = blank_safe(&parsed);
    if blanked == parsed {
        return Some(tree);
    }
    let retry = parser.parse(&blanked, None)?;
    Some(if retry.root_node().has_error() { tree } else { retry })
}

fn blank_safe(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("safe") {
        let before = rest[..at].chars().next_back();
        let after = rest[at + 4..].trim_start();
        let word = before.is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
            && rest[at + 4..].starts_with(char::is_whitespace)
            && (after.starts_with("fn ") || after.starts_with("static "));
        out.push_str(&rest[..at]);
        out.push_str(if word { "    " } else { "safe" });
        rest = &rest[at + 4..];
    }
    out.push_str(rest);
    out
}

fn first_error(node: Node) -> Option<Node> {
    if node.is_error() || node.is_missing() {
        return Some(node);
    }
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .collect::<Vec<_>>()
        .into_iter()
        .filter(Node::has_error)
        .find_map(first_error)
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
    let before = &text[..at];
    let line_start = before.rfind('\n').map_or(0, |n| n + 1);
    (before.matches('\n').count() + 1, before[line_start..].chars().count() + 1)
}

fn position(node: Node, text: &str) -> (usize, usize) {
    let start = node.start_position();
    let line = text.split('\n').nth(start.row).unwrap_or("");
    let before = line.get(..start.column.min(line.len())).unwrap_or("");
    (start.row + 1, before.chars().count() + 1)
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
