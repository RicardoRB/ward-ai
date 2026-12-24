//! Valid Rust that tree-sitter-rust 0.24 rejects, and where a file that does not parse breaks.
//! What it reads wrongly without an error is rewritten before the first parse, by
//! [`jumps`](super::readable::jumps).
//!
//! tree-sitter reads no tuple-struct field by its index in a struct pattern (`S { 0: x }`), so the
//! first digit of such an index is written as a letter, which makes it a field name.
//!
//! tree-sitter has no place for an outer attribute on a struct-pattern field, a closure parameter
//! or an expression outside a statement or a list, and it reads `dyn 'a + T` with a lifetime
//! first as an error. When the plain parse fails, the text is rewritten at those places, without
//! changing its length, so every byte offset stays valid, and parsed again. A rewrite stays only
//! when the first place that does not parse moves later.

use super::lexer::{Lexeme, lex};
use super::readable::{extern_types, jumps, primitive_macros};
use std::ops::Range;
use tree_sitter::{Node, Parser, Tree};

/// The qualifier of an extern block item that the parser does not know.
const SAFE: &str = "safe";
/// What a `safe` qualifier is read as: blanks of its length.
const BLANKED_SAFE: &str = "    ";

/// The most rounds of rewrites of one file.
const MAX_ROUNDS: usize = 16;

/// The most rewrites tried in one round, nearest to the failure first.
const TRIES_PER_ROUND: usize = 3;

/// The position that stands for a parse with no failure.
const NO_FAILURE: usize = usize::MAX;

/// How far a parse got: the start and the end of its first error node and the byte of the first
/// token it does not accept. A rewrite that helps moves the first error later, or makes it longer
/// where it starts at the same byte, or moves the token.
type Reach = (usize, usize, usize);

/// The reach of a parse with no error.
const ALL: Reach = (NO_FAILURE, NO_FAILURE, NO_FAILURE);

/// The tree of a file and the outer attributes that tree-sitter does not see: their bytes are
/// blank in the text it parsed.
pub(super) struct Parsed {
    pub(super) tree: Tree,
    pub(super) hidden: Vec<Range<usize>>,
    /// The byte of the first token that does not parse, [`NO_FAILURE`] when all of it does.
    pub(super) failure: usize,
}

/// One same-length rewrite of the text that tree-sitter reads.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Rewrite {
    /// An outer attribute `#[..]`, blanked.
    Attribute(Range<usize>),
    /// The lifetime of `dyn 'a + T`, read as a type name (`'a` as `La`); the shape pass takes
    /// the token from the original text.
    DynLifetime(Range<usize>),
}

impl Rewrite {
    fn range(&self) -> &Range<usize> {
        match self {
            Self::Attribute(r) | Self::DynLifetime(r) => r,
        }
    }

    fn apply(&self, text: &mut [u8]) {
        match self {
            Self::Attribute(r) => blank(&mut text[r.clone()]),
            Self::DynLifetime(r) => text[r.start] = b'L',
        }
    }
}

/// The tree-sitter tree of `text`, rewritten where tree-sitter-rust cannot read valid Rust.
pub(super) fn parse(text: &str) -> Option<Parsed> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_rust::LANGUAGE.into()).ok()?;
    // tree-sitter lexers stop at a NUL byte; U+0001 lexes the same inside strings and comments.
    let parsed = jumps(text.replace('\0', "\u{1}"));
    let plain = parser.parse(&parsed, None)?;
    if !plain.root_node().has_error() {
        return Some(Parsed { tree: plain, hidden: Vec::new(), failure: NO_FAILURE });
    }
    let tokens = lex(text).tokens;
    let named = name_index_fields(blank_safe(&parsed), &tokens);
    let base = extern_types(primitive_macros(named, &tokens), &tokens);
    let tree = if base == parsed { plain } else { parser.parse(&base, None)? };
    if !tree.root_node().has_error() {
        return Some(Parsed { tree, hidden: Vec::new(), failure: NO_FAILURE });
    }
    let rewrites = rewrites_of(&tokens);
    if rewrites.is_empty() {
        let failure = first_unaccepted(tree.root_node(), &tokens, base.as_bytes());
        return Some(Parsed { tree, hidden: Vec::new(), failure });
    }
    Some(recover(&mut parser, base, tree, &tokens, &rewrites))
}

/// The text and tree of the best attempt so far.
struct Attempt {
    text: Vec<u8>,
    tree: Tree,
    reach: Reach,
    applied: Vec<Rewrite>,
}

fn recover(
    parser: &mut Parser,
    text: String,
    tree: Tree,
    tokens: &[Lexeme],
    rewrites: &[Rewrite],
) -> Parsed {
    let reach = reach_of(&tree, tokens, text.as_bytes());
    let mut best = Attempt { text: text.into_bytes(), tree, reach, applied: Vec::new() };
    for _ in 0..MAX_ROUNDS {
        if best.reach == ALL {
            break;
        }
        match advance(parser, &best, tokens, rewrites) {
            Some(next) => best = next,
            None => break,
        }
    }
    let hidden: Vec<Range<usize>> = best
        .applied
        .iter()
        .filter(|r| matches!(r, Rewrite::Attribute(_)))
        .map(|r| r.range().clone())
        .collect();
    let failure = best.reach.2;
    log::debug!(
        "event=rust_text_rewritten rewrites={} attributes={} parsed={}",
        best.applied.len(),
        hidden.len(),
        failure == NO_FAILURE
    );
    Parsed { tree: best.tree, hidden, failure }
}

/// The attempt that adds the nearest rewrite after the failure of `best` and moves the failure
/// later.
fn advance(
    parser: &mut Parser,
    best: &Attempt,
    tokens: &[Lexeme],
    rewrites: &[Rewrite],
) -> Option<Attempt> {
    let from = first_error(best.tree.root_node())?.start_byte();
    rewrites
        .iter()
        .filter(|r| r.range().end > from && !best.applied.contains(r))
        .take(TRIES_PER_ROUND)
        .find_map(|r| try_rewrite(parser, best, tokens, r))
}

fn try_rewrite(parser: &mut Parser, best: &Attempt, tokens: &[Lexeme], rewrite: &Rewrite) -> Option<Attempt> {
    let mut text = best.text.clone();
    rewrite.apply(&mut text);
    let tree = parser.parse(&text, None)?;
    let reach = reach_of(&tree, tokens, &text);
    if reach <= best.reach {
        return None;
    }
    let mut applied = best.applied.clone();
    applied.push(rewrite.clone());
    Some(Attempt { text, tree, reach, applied })
}

fn reach_of(tree: &Tree, tokens: &[Lexeme], text: &[u8]) -> Reach {
    let root = tree.root_node();
    first_error(root).map_or(ALL, |e| {
        (e.start_byte(), e.end_byte(), first_unaccepted(root, tokens, text))
    })
}

/// The rewrites of the tokens of a file in source order: each outer attribute and each lifetime
/// that opens a `dyn` bound list.
fn rewrites_of(tokens: &[Lexeme]) -> Vec<Rewrite> {
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        match token.kind.as_str() {
            "'#'" => out.extend(attribute_at(tokens, i).map(Rewrite::Attribute)),
            "'dyn'" => out.extend(dyn_lifetime_at(tokens, i).map(Rewrite::DynLifetime)),
            _ => {}
        }
    }
    out
}

/// The bytes of the outer attribute that opens at token `i`.
fn attribute_at(tokens: &[Lexeme], i: usize) -> Option<Range<usize>> {
    if tokens.get(i + 1)?.kind != "'['" {
        return None;
    }
    let mut depth = 0_usize;
    for token in &tokens[i + 1..] {
        match token.kind.as_str() {
            "'['" => depth += 1,
            "']'" => {
                depth -= 1;
                if depth == 0 {
                    return Some(tokens[i].start..token.end);
                }
            }
            _ => {}
        }
    }
    None
}

/// The bytes of the lifetime of `dyn 'a +` at token `i`.
fn dyn_lifetime_at(tokens: &[Lexeme], i: usize) -> Option<Range<usize>> {
    let lifetime = tokens.get(i + 1)?;
    let named = lifetime.kind.starts_with("''") || lifetime.kind == "LIFETIME_OR_LABEL";
    (named && tokens.get(i + 2)?.kind == "'+'").then_some(lifetime.start..lifetime.end)
}

/// Blanks bytes with spaces, keeping line breaks.
pub(super) fn blank(bytes: &mut [u8]) {
    for b in bytes {
        if *b != b'\n' && *b != b'\r' {
            *b = b' ';
        }
    }
}

/// `text` with only the bytes of `keep` left, every other byte blank: the attribute alone, at
/// its own offsets.
pub(super) fn only(text: &str, keep: &Range<usize>) -> String {
    let mut bytes = text.as_bytes().to_vec();
    blank(&mut bytes[..keep.start]);
    blank(&mut bytes[keep.end..]);
    String::from_utf8(bytes).unwrap_or_default()
}

/// The tree of one outer attribute at its own offsets in a text of the length of the file.
pub(super) fn attribute_tree(text: &str, range: &Range<usize>) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_rust::LANGUAGE.into()).ok()?;
    let tree = parser.parse(only(&text.replace('\0', "\u{1}"), range), None)?;
    (!tree.root_node().has_error()).then_some(tree)
}

/// The kinds of the tokens that can stand before the name of a struct field.
const BEFORE_FIELD: [&str; 3] = ["'{'", "','", "']'"];

/// `text` with each integer that names a field, after `{`, `,` or an attribute and before `:`,
/// written as a name of the same length. The shape pass takes the token from the original text.
fn name_index_fields(text: String, tokens: &[Lexeme]) -> String {
    let mut bytes = text.into_bytes();
    for (at, index) in tokens.iter().enumerate().skip(1) {
        let named = BEFORE_FIELD.contains(&tokens[at - 1].kind.as_str()) && tokens.get(at + 1).is_some_and(|next| next.kind == "':'");
        if named && index.kind == "INTEGER_LITERAL" {
            bytes[index.start] = b'f';
        }
    }
    String::from_utf8(bytes).unwrap_or_default()
}

/// A `safe` item qualifier of an extern block (Rust 2024), which tree-sitter-rust 0.24 does not
/// know, read as blank.
fn blank_safe(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(SAFE) {
        let before = rest[..at].chars().next_back();
        let after = rest[at + SAFE.len()..].trim_start();
        let word = before.is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
            && rest[at + SAFE.len()..].starts_with(char::is_whitespace)
            && (after.starts_with("fn ") || after.starts_with("static "));
        out.push_str(&rest[..at]);
        out.push_str(if word { BLANKED_SAFE } else { SAFE });
        rest = &rest[at + SAFE.len()..];
    }
    out.push_str(rest);
    out
}

/// The first `ERROR` or `MISSING` node of a tree.
pub(super) fn first_error(node: Node) -> Option<Node> {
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

/// The kinds of the containers whose children are statements or items.
const SEQUENCES: [&str; 4] = ["block", "source_file", "declaration_list", "match_block"];

/// The kinds of a leaf that opens a statement, an item or a pattern.
const OPENERS: [&str; 21] = [
    "let", "fn", "struct", "enum", "trait", "impl", "mod", "use", "const", "static", "type", "if",
    "match", "while", "for", "loop", "return", "unsafe", "pub", "identifier", "type_identifier",
];

/// The byte of the first token that a tree with an error does not accept.
///
/// A `MISSING` node and an `ERROR` that holds skipped tokens start at the token. An `ERROR` that
/// holds the valid start of a statement, popped by tree-sitter before it resumed, ends before
/// the token it could not read: that is the next token of `text`, or the end of the file.
pub(super) fn first_unaccepted(root: Node, tokens: &[Lexeme], text: &[u8]) -> usize {
    let Some(error) = first_error(root) else {
        return NO_FAILURE;
    };
    if !wraps_valid_start(error) {
        return error.start_byte();
    }
    let end = error.end_byte();
    // A token of an attribute that was blanked is not in the text tree-sitter read.
    tokens[tokens.partition_point(|t| t.start < end)..]
        .iter()
        .find(|t| text.get(t.start).is_some_and(|b| *b != b' '))
        .map_or(text.len(), |t| t.start)
}

/// Whether `error` is a statement or item start that parsed until the token after it.
fn wraps_valid_start(error: Node) -> bool {
    error.is_error()
        && error.parent().is_some_and(|p| SEQUENCES.contains(&p.kind()))
        && leaves(error) >= 2
        && first_leaf(error).is_some_and(|l| OPENERS.contains(&l.kind()))
}

fn leaves(node: Node) -> usize {
    if node.child_count() == 0 {
        return 1;
    }
    let mut cursor = node.walk();
    node.children(&mut cursor).map(leaves).sum()
}

fn first_leaf(node: Node) -> Option<Node> {
    let mut cursor = node.walk();
    let first = node.children(&mut cursor).next();
    match first {
        Some(child) => first_leaf(child),
        None => Some(node),
    }
}
