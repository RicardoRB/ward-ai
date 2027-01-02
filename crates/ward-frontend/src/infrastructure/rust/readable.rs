//! Valid Rust that tree-sitter-rust reads wrongly or rejects, and the edits that make it read it
//! right.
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

use super::lexer::Lexeme;
use super::recovery::{View, blank_edit};
use ward_frontend_core::infrastructure::repair::{Edit, overwrite};

/// What a `break` is written as.
const BREAK_AS: &str = "yield";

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
    let jumping = may_jump(&text);
    if !jumping && !may_call_primitive(&text) {
        return text;
    }
    let mut view = View::of(&text);
    let mut out = text;
    if jumping {
        for i in 0..view.tokens.len() {
            for edit in break_value(&view, i).into_iter().chain(return_value(&view, i)) {
                overwrite(&mut out, &edit);
            }
        }
        view = View::of(&out);
    }
    for i in 0..view.tokens.len() {
        for edit in primitive_macro(&view, i) {
            overwrite(&mut out, &edit);
        }
    }
    out
}

/// Whether `text` can hold a jump to rewrite: a cheap look that spares lexing most files.
pub(super) fn may_jump(text: &str) -> bool {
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
pub(super) fn break_value(view: &View, i: usize) -> Vec<Edit> {
    let tokens = &view.tokens;
    if tokens[i].kind != "'break'" {
        return Vec::new();
    }
    let label = tokens.get(i + 1).filter(|t| LABELS.contains(&t.kind.as_str()));
    let value = i + 1 + usize::from(label.is_some());
    if !tokens.get(value).is_some_and(|t| VALUE_OR_OPERATOR.contains(&t.kind.as_str())) {
        return Vec::new();
    }
    let mut edits = vec![Edit { range: tokens[i].start..tokens[i].end, replacement: BREAK_AS.to_owned() }];
    edits.extend(label.map(|label| blank_edit(&view.text, label.start..label.end)));
    edits.extend(prefix_value(view, value, label.map(|label| label.end)));
    edits
}

/// The `return` at token `i` whose value starts with an operator that is also a prefix.
pub(super) fn return_value(view: &View, i: usize) -> Vec<Edit> {
    if view.tokens[i].kind != "'return'" {
        return Vec::new();
    }
    prefix_value(view, i + 1, None).into_iter().collect()
}

/// The first token of the value of a jump, at token `at`, written as a prefix. `blanked` is the
/// end of a label of the jump, which is blank in the result.
fn prefix_value(view: &View, at: usize, blanked: Option<usize>) -> Option<Edit> {
    let token = view.tokens.get(at)?;
    let blank_at = |byte: usize| Some(Edit { range: byte..byte + 1, replacement: " ".to_owned() });
    match token.kind.as_str() {
        "'&&'" => blank_at(token.start + 1),
        "'..='" if view.tokens.get(at + 1).is_some_and(|t| !CLOSERS.contains(&t.kind.as_str())) => {
            blank_at(token.start + 2)
        }
        "'||'" => split_bars(view, token.start, blanked == Some(token.start)),
        _ => None,
    }
}

/// `||`, the empty parameter list of a closure, written as `| |` from the blank before it.
fn split_bars(view: &View, at: usize, blanked: bool) -> Option<Edit> {
    let blank_before = blanked || at > 0 && matches!(view.text.as_bytes()[at - 1], b' ' | b'\t');
    blank_before.then(|| Edit { range: at - 1..at + 1, replacement: "| ".to_owned() })
}

/// Whether a `!` of `text` follows the name of a primitive type.
fn may_call_primitive(text: &str) -> bool {
    text.match_indices('!').any(|(at, _)| {
        let before = text[..at].trim_end();
        PRIMITIVES.iter().any(|name| before.ends_with(name))
    })
}

/// The name of the macro at token `i`, when it is that of a primitive type, given a name that is
/// none.
pub(super) fn primitive_macro(view: &View, i: usize) -> Vec<Edit> {
    let tokens = &view.tokens;
    let name = &tokens[i];
    let called = tokens.get(i + 1).is_some_and(|t| t.kind == "'!'")
        && tokens.get(i + 2).is_some_and(|t| matches!(t.kind.as_str(), "'('" | "'['" | "'{'"));
    let word = &view.text[name.start..name.end];
    if !called || !PRIMITIVES.contains(&word) {
        return Vec::new();
    }
    let first = word[..1].to_ascii_uppercase();
    vec![Edit { range: name.start..name.start + 1, replacement: first }]
}

/// The visibility of the type of an extern block at token `i`, blanked.
pub(super) fn extern_type_visibility(view: &View, i: usize) -> Vec<Edit> {
    if view.tokens[i].kind != "'type'" || !view.in_extern_block(i) {
        return Vec::new();
    }
    let visibility = visibility_start(&view.tokens, i)
        .map(|first| view.tokens[first].start..view.tokens[i - 1].end);
    visibility.map(|range| blank_edit(&view.text, range)).into_iter().collect()
}

/// For each token, whether the innermost `{` around it opens an extern block.
pub(super) fn extern_block_members(tokens: &[Lexeme]) -> Vec<bool> {
    let mut blocks = Vec::new();
    let mut members = Vec::with_capacity(tokens.len());
    for (i, token) in tokens.iter().enumerate() {
        match token.kind.as_str() {
            "'{'" => blocks.push(opens_extern_block(tokens, i)),
            "'}'" => {
                blocks.pop();
            }
            _ => {}
        }
        members.push(blocks.last() == Some(&true));
    }
    members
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

/// The index of the `pub` of the visibility that ends right before token `i`.
pub(super) fn visibility_start(tokens: &[Lexeme], i: usize) -> Option<usize> {
    let last = i.checked_sub(1)?;
    let at = match tokens.get(last)?.kind.as_str() {
        "')'" => tokens[..last].iter().rposition(|t| t.kind == "'('")?.checked_sub(1)?,
        _ => last,
    };
    (tokens.get(at)?.kind == "'pub'").then_some(at)
}
