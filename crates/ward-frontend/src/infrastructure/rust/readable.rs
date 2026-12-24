//! Valid Rust that tree-sitter-rust reads wrongly or rejects, written so that it reads it right.
//!
//! Every rewrite keeps the length of the text, so every byte offset stays valid, and the shape
//! pass takes the tokens from the original text, so no rewrite shows in the shaped tree.
//!
//! - tree-sitter reads `break (x).min(y)` as a method call on a call of `break`. A `break` whose
//!   next token can both start its value and continue an expression is written as `yield`, which
//!   tree-sitter gives the whole value, and the label of the jump is blanked.
//! - tree-sitter reads `||`, `&&` and `..=` after `break` or `return` as operators between the
//!   jump and what follows, so each is written as the prefix it is.
//! - tree-sitter takes the name of a primitive type before `!` for the type, not for a macro, so
//!   the name gets an upper-case first letter.
//! - tree-sitter reads no visibility before a type of an extern block, so it is blanked.

use super::lexer::{Lexeme, lex};
use super::recovery::blank;
use std::ops::Range;

/// What a `break` is written as.
const BREAK_AS: &[u8] = b"yield";

/// The kinds of a token that can start the value of a jump and also continue an expression.
const VALUE_OR_OPERATOR: [&str; 12] =
    ["'('", "'['", "'|'", "'||'", "'<'", "'<<'", "'&'", "'&&'", "'*'", "'-'", "'..'", "'..='"];

/// The kinds of a label.
const LABELS: [&str; 3] = ["LIFETIME_OR_LABEL", "''static'", "''_'"];

/// The kinds of a token before which `..=` has no value to take.
const CLOSERS: [&str; 5] = ["';'", "','", "')'", "']'", "'}'"];

/// The names of the primitive types of tree-sitter-rust.
const PRIMITIVES: [&str; 17] = [
    "u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64", "u128", "i128", "isize", "usize", "f32",
    "f64", "bool", "str", "char",
];

/// `text`, the arguments of a macro, with its jumps and the names of its macros readable.
pub(super) fn arguments(text: String) -> String {
    let text = jumps(text);
    if !may_call_primitive(&text) {
        return text;
    }
    let tokens = lex(&text).tokens;
    primitive_macros(text, &tokens)
}

/// `text` with each `break` and `return` that tree-sitter would read wrongly written so that it
/// takes its whole value.
pub(super) fn jumps(text: String) -> String {
    if !may_jump(&text) {
        return text;
    }
    let tokens = lex(&text).tokens;
    let mut bytes = text.into_bytes();
    for (i, token) in tokens.iter().enumerate() {
        match token.kind.as_str() {
            "'break'" => rewrite_break(&mut bytes, &tokens, i),
            "'return'" => rewrite_value(&mut bytes, &tokens, i + 1),
            _ => {}
        }
    }
    String::from_utf8(bytes).unwrap_or_default()
}

/// Whether `text` can hold a jump to rewrite: a cheap look that spares lexing most files.
fn may_jump(text: &str) -> bool {
    let followed = |word: &str, by: &[&str]| {
        text.match_indices(word).any(|(at, _)| {
            let rest = text[at + word.len()..].trim_start();
            by.iter().any(|start| rest.starts_with(start))
        })
    };
    followed("break", &["(", "[", "|", "<", "&", "*", "-", "..", "'", "/"])
        || followed("return", &["||", "&&", "..=", "/"])
}

/// The `break` at token `i`, with its label, when a value follows that reads as an operator.
fn rewrite_break(bytes: &mut [u8], tokens: &[Lexeme], i: usize) {
    let label = tokens.get(i + 1).filter(|t| LABELS.contains(&t.kind.as_str()));
    let value = i + 1 + usize::from(label.is_some());
    if !tokens.get(value).is_some_and(|t| VALUE_OR_OPERATOR.contains(&t.kind.as_str())) {
        return;
    }
    bytes[tokens[i].start..tokens[i].end].copy_from_slice(BREAK_AS);
    if let Some(label) = label {
        blank(&mut bytes[label.start..label.end]);
    }
    rewrite_value(bytes, tokens, value);
}

/// The first token of the value of a jump, at token `at`, written as a prefix.
fn rewrite_value(bytes: &mut [u8], tokens: &[Lexeme], at: usize) {
    let Some(token) = tokens.get(at) else {
        return;
    };
    match token.kind.as_str() {
        "'&&'" => bytes[token.start + 1] = b' ',
        "'..='" if tokens.get(at + 1).is_some_and(|t| !CLOSERS.contains(&t.kind.as_str())) => {
            bytes[token.start + 2] = b' ';
        }
        "'||'" => split_bars(bytes, token.start),
        _ => {}
    }
}

/// `||`, the empty parameter list of a closure, written as `| |` from the blank before it.
fn split_bars(bytes: &mut [u8], at: usize) {
    if at > 0 && matches!(bytes[at - 1], b' ' | b'\t') {
        bytes[at - 1] = b'|';
        bytes[at] = b' ';
    }
}

/// Whether a `!` of `text` follows the name of a primitive type.
fn may_call_primitive(text: &str) -> bool {
    text.match_indices('!').any(|(at, _)| {
        let before = text[..at].trim_end();
        PRIMITIVES.iter().any(|name| before.ends_with(name))
    })
}

/// `text` with each macro that has the name of a primitive type given a name that is none.
pub(super) fn primitive_macros(text: String, tokens: &[Lexeme]) -> String {
    let mut bytes = text.into_bytes();
    for (i, name) in tokens.iter().enumerate() {
        let called = tokens.get(i + 1).is_some_and(|t| t.kind == "'!'")
            && tokens.get(i + 2).is_some_and(|t| matches!(t.kind.as_str(), "'('" | "'['" | "'{'"));
        if called && PRIMITIVES.iter().any(|p| p.as_bytes() == &bytes[name.start..name.end]) {
            bytes[name.start] = bytes[name.start].to_ascii_uppercase();
        }
    }
    String::from_utf8(bytes).unwrap_or_default()
}

/// `text` with the visibility of each type of an extern block blanked.
pub(super) fn extern_types(text: String, tokens: &[Lexeme]) -> String {
    let mut bytes = text.into_bytes();
    let mut blocks = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        match token.kind.as_str() {
            "'{'" => blocks.push(opens_extern_block(tokens, i)),
            "'}'" => {
                blocks.pop();
            }
            "'type'" if blocks.last() == Some(&true) => {
                if let Some(visibility) = visibility_before(tokens, i) {
                    blank(&mut bytes[visibility]);
                }
            }
            _ => {}
        }
    }
    String::from_utf8(bytes).unwrap_or_default()
}

/// Whether the `{` at token `i` follows `extern` or `extern "abi"`.
fn opens_extern_block(tokens: &[Lexeme], i: usize) -> bool {
    let head = &tokens[..i];
    let head = match head.split_last() {
        Some((abi, rest)) if abi.kind.ends_with("STRING_LITERAL") => rest,
        _ => head,
    };
    head.last().is_some_and(|t| t.kind == "'extern'")
}

/// The bytes of `pub` or `pub(..)` that end right before token `i`.
fn visibility_before(tokens: &[Lexeme], i: usize) -> Option<Range<usize>> {
    let first = visibility_start(tokens, i)?;
    Some(tokens[first].start..tokens[i - 1].end)
}

/// The index of the `pub` of the visibility that ends right before token `i`.
pub(super) fn visibility_start(tokens: &[Lexeme], i: usize) -> Option<usize> {
    let last = i.checked_sub(1)?;
    let at = match tokens.get(last)?.kind.as_str() {
        "')'" => tokens[..last].iter().rposition(|t| t.kind == "'('")?.checked_sub(1)?,
        _ => last,
    };
    (tokens.get(at)?.kind == "'pub'").then_some(at)
}
