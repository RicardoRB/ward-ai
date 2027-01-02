//! One parse of a TypeScript or JavaScript source: the tokens the formatter lays out, the tokens and
//! rule kinds the safety checks compare, and the first syntax error line.

use super::collector::Collector;
use super::text;
use crate::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_analysis_api::domain::format::{FormatRule, FormatSyntaxTree, FormatToken};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The text of a leaf is stored under this field; a rule has none.
const TEXT_FIELD: &str = "text";
const EOF_KIND: &str = "EOF";
const COMMENT_KIND: &str = "comment";
const COMMA: &str = ",";

/// One leaf of the shaped tree: a token of the lexer or a comment.
#[derive(Debug, Clone)]
pub(super) struct Leaf {
    /// The token name, or `comment`.
    pub(super) kind: String,
    /// The exact text.
    pub(super) text: String,
    /// The index of the first character, in code points.
    pub(super) start: usize,
    /// The index after the last character, in code points.
    pub(super) end: usize,
    /// The line where the leaf starts, from 1.
    pub(super) line: usize,
    /// Whether the leaf is on the hidden channel.
    pub(super) comment: bool,
}

/// A source text indexed by code points, as the ANTLR positions of the tree count them.
pub(super) struct SourceText<'a> {
    text: &'a str,
    /// The byte offset of each code point, then the length of the text.
    bytes: Vec<usize>,
}

impl<'a> SourceText<'a> {
    fn new(text: &'a str) -> Self {
        let mut bytes: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
        bytes.push(text.len());
        Self { text, bytes }
    }

    /// The text of code points `start..end`, empty when the range is empty.
    pub(super) fn slice(&self, start: usize, end: usize) -> &'a str {
        let last = self.bytes.len() - 1;
        let (from, to) = (start.min(last), end.min(last));
        if to <= from {
            ""
        } else {
            &self.text[self.bytes[from]..self.bytes[to]]
        }
    }

    /// The code-point length of the text.
    fn len(&self) -> usize {
        self.bytes.len() - 1
    }

    /// The 1-based line of a code point.
    fn line_of(&self, index: usize) -> usize {
        self.slice(0, index).matches('\n').count() + 1
    }
}

/// The parse of one source.
#[derive(Debug, Clone, Default)]
pub(super) struct EcmaParse {
    /// The code tokens and comments in order, template literals and JSX elements as one token each.
    pub(super) tokens: Vec<super::token::EcmaToken>,
    /// Every non-whitespace token in order, comments typed `comment`.
    pub(super) syntax_tokens: Vec<FormatToken>,
    /// The parse-tree rule kinds in pre-order.
    pub(super) rules: Vec<FormatRule>,
    /// The line of the first syntax error, if any.
    pub(super) error_line: Option<usize>,
}

impl EcmaParse {
    /// What the safety checks need from this parse. A comma that ends a list before its closing
    /// bracket does not change the meaning, so the checks compare the lists without it.
    pub(super) fn to_syntax_tree(&self) -> FormatSyntaxTree {
        FormatSyntaxTree {
            error_line: self.error_line,
            tokens: without_list_ending_commas(&self.syntax_tokens),
            rules: self.rules.clone(),
        }
    }

    fn refused(line: usize) -> Self {
        Self {
            error_line: Some(line),
            ..Self::default()
        }
    }
}

/// Parses a TypeScript source. The formatter gets no file name, so the source is parsed without
/// JSX first, and again with JSX when that has a syntax error.
pub(super) fn type_script(source: &str) -> EcmaParse {
    let plain = parse(source, TypeScriptFrontend::shape_text(source, false));
    if plain.error_line.is_none() {
        return plain;
    }
    let with_jsx = parse(source, TypeScriptFrontend::shape_text(source, true));
    if with_jsx.error_line.is_some() {
        plain
    } else {
        with_jsx
    }
}

/// Parses a JavaScript source, with JSX recognized.
pub(super) fn java_script(source: &str) -> EcmaParse {
    parse(source, JavaScriptFrontend::shape_text(source))
}

fn parse(source: &str, shaped: Result<SyntaxNode, (usize, usize)>) -> EcmaParse {
    match shaped {
        Ok(tree) => read(source, &tree),
        Err((line, _)) => EcmaParse::refused(line),
    }
}

/// Reads the leaves and rules of a shaped tree. Every character outside a leaf must be whitespace:
/// a tree read with text the frontend left out (Flow types) does not cover the source, and is
/// refused as a syntax error, as the lexer of the Java formatter refused it.
fn read(source: &str, tree: &SyntaxNode) -> EcmaParse {
    let text = SourceText::new(source);
    let mut rules = Vec::new();
    let mut leaves = Vec::new();
    walk(tree, &mut rules, &mut leaves);
    leaves.sort_by_key(|leaf| leaf.start);
    let mut collector = Collector::new(&text);
    let mut syntax_tokens = Vec::new();
    let mut error = None;
    let mut position = 0;
    for leaf in &leaves {
        error = error.or_else(|| gap(&text, position, leaf.start, &mut collector));
        if leaf.comment && is_blank(&leaf.text) {
            collector.whitespace();
        } else {
            syntax_tokens.push(syntax_token(leaf));
            collector.leaf(leaf);
        }
        position = position.max(leaf.end);
    }
    error = error.or_else(|| gap(&text, position, text.len(), &mut collector));
    if let Some(line) = error {
        return EcmaParse::refused(line);
    }
    EcmaParse {
        tokens: collector.finish(),
        syntax_tokens,
        rules,
        error_line: None,
    }
}

/// Notes the whitespace between two leaves, or returns the line of a character no leaf holds.
fn gap(text: &SourceText, from: usize, to: usize, collector: &mut Collector) -> Option<usize> {
    let between = text.slice(from, to);
    if between.is_empty() {
        return None;
    }
    match between.chars().position(|c| !is_space(c)) {
        Some(offset) => Some(text.line_of(from + offset)),
        None => {
            collector.whitespace();
            None
        }
    }
}

fn walk(node: &SyntaxNode, rules: &mut Vec<FormatRule>, leaves: &mut Vec<Leaf>) {
    let Some(text) = node.fields.get(TEXT_FIELD) else {
        rules.push(FormatRule {
            kind: node.kind.to_string(),
            line: node.span.start_line(),
        });
        for child in &node.children {
            walk(child, rules, leaves);
        }
        return;
    };
    if node.kind == EOF_KIND {
        return;
    }
    leaves.push(Leaf {
        kind: node.kind.to_string(),
        text: text.clone(),
        start: node.span.start_offset(),
        end: node.span.end_offset(),
        line: node.span.start_line(),
        comment: node.kind == COMMENT_KIND,
    });
}

fn syntax_token(leaf: &Leaf) -> FormatToken {
    FormatToken {
        token_type: leaf.kind.clone(),
        text: leaf.text.clone(),
        line: leaf.line,
    }
}

/// The characters of the lexers' `WhiteSpaces` and `LineTerminator` tokens.
const fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\u{b}' | '\u{c}' | ' ' | '\u{a0}' | '\r' | '\n' | '\u{2028}' | '\u{2029}'
    )
}

/// A run of spaces the tree keeps as a comment (one with a no-break space).
fn is_blank(text: &str) -> bool {
    text.chars().all(is_space)
}

fn without_list_ending_commas(tokens: &[FormatToken]) -> Vec<FormatToken> {
    (0..tokens.len())
        .filter(|&index| !is_list_ending_comma(tokens, index))
        .map(|index| tokens[index].clone())
        .collect()
}

/// A comma before a closer that follows a value; one after a comma or an opener is a hole.
fn is_list_ending_comma(tokens: &[FormatToken], index: usize) -> bool {
    if tokens[index].text != COMMA || index == 0 || index + 1 >= tokens.len() {
        return false;
    }
    text::is_closer(&tokens[index + 1].text) && text::ends_value(&tokens[index - 1].text)
}
