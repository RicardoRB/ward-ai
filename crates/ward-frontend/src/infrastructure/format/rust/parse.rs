//! One parse of a Rust source for the formatter: the significant tokens (code and comments) with
//! their lines, the shaped tree, and the rule kinds in pre-order for the safety checks.

use crate::infrastructure::rust::format_parse;
use ward_analysis_api::domain::format::FormatRule;
use ward_analysis_api::domain::ir::SyntaxNode;

/// One code token or comment.
pub(super) struct Token {
    /// The ANTLR display name, or `comment`.
    pub(super) kind: String,
    pub(super) text: String,
    /// The 1-based line where it starts.
    pub(super) line: usize,
    pub(super) start: usize,
    pub(super) end: usize,
}

impl Token {
    pub(super) fn is_comment(&self) -> bool {
        self.kind == "comment"
    }
}

pub(super) struct Parsed {
    pub(super) tokens: Vec<Token>,
    pub(super) tree: SyntaxNode,
}

/// Parses `source`, or returns the line of its first syntax error.
pub(super) fn parse(source: &str) -> Result<Parsed, usize> {
    let (tree, lexemes) = format_parse(source).map_err(|(line, _)| line)?;
    let mut line = 1;
    let mut at = 0;
    let tokens = lexemes
        .into_iter()
        .map(|lexeme| {
            line += source[at..lexeme.start].matches('\n').count();
            at = lexeme.start;
            Token {
                kind: lexeme.kind,
                text: source[lexeme.start..lexeme.end].to_owned(),
                line,
                start: lexeme.start,
                end: lexeme.end,
            }
        })
        .collect();
    Ok(Parsed { tokens, tree })
}

/// Whether `node` is a rule (not a token or comment leaf).
pub(super) fn is_rule(node: &SyntaxNode) -> bool {
    !node.fields.contains_key("text")
}

/// Every rule of the tree in pre-order, with the line where it starts.
pub(super) fn rules(tree: &SyntaxNode) -> Vec<FormatRule> {
    let mut found = Vec::new();
    let mut pending = vec![tree];
    while let Some(node) = pending.pop() {
        found.push(FormatRule {
            kind: node.kind.to_string(),
            line: node.span.start_line(),
        });
        pending.extend(node.children.iter().rev().filter(|c| is_rule(c)));
    }
    found
}
