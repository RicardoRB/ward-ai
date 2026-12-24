//! Valid Rust that tree-sitter-rust reads wrongly or rejects, written so that it reads it right.
//!
//! Every rewrite keeps the length of the text, so every byte offset stays valid, and the shape
//! pass takes the tokens from the original text, so no rewrite shows in the shaped tree.
//!
//! - tree-sitter takes the name of a primitive type before `!` for the type, not for a macro, so
//!   the name gets an upper-case first letter.
//! - tree-sitter reads no visibility before a type of an extern block, so it is blanked.

use super::lexer::{Lexeme, lex};
use super::recovery::blank;
use std::ops::Range;

/// The names of the primitive types of tree-sitter-rust.
const PRIMITIVES: [&str; 17] = [
    "u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64", "u128", "i128", "isize", "usize", "f32",
    "f64", "bool", "str", "char",
];

/// `text`, the arguments of a macro, with the names of its macros readable.
pub(super) fn arguments(text: String) -> String {
    if !may_call_primitive(&text) {
        return text;
    }
    let tokens = lex(&text).tokens;
    primitive_macros(text, &tokens)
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
