//! What tree-sitter 0.23 cannot read around tagged templates: type arguments before the template
//! (``tag<T>`x` ``) and the escapes that only a tagged template allows (``String.raw`C:\users` ``).
//!
//! Both repairs keep every byte offset: the parse text hides the words, the builder reads them
//! from the original text.

use super::edits::{change, write};
use super::view::View;
use ward_frontend_core::infrastructure::repair::Edit;
use crate::infrastructure::typescript::flow::kind::Kind;
use crate::infrastructure::typescript::tagged_template::with_type_arguments;

/// `uXXXX` and `xNN`: the letter and the digits of an escape after the backslash.
const UNICODE_ESCAPE_LEN: usize = 5;
const HEX_ESCAPE_LEN: usize = 3;

/// How far back from a `>` the matching `<` is searched.
const REACH: usize = 1000;

/// The type argument list right before the template that token `i` opens (`<T>` of ``tag<T>`x` ``),
/// blanked, so tree-sitter reads a call with a template argument. TypeScript reads these tokens as
/// type arguments whenever they parse as such, so the list is hidden only when it does (see
/// `with_type_arguments`). The builder reads the list again from the original text (see
/// `push_hidden_type_arguments`). A grammar reads the list as comparisons without an error, so this
/// is a rewrite.
pub(super) fn template_type_arguments(view: &View, i: usize) -> Vec<Edit> {
    if view.code.text(i) != "`" {
        return Vec::new();
    }
    let text = view.text.as_str();
    let Some((lt, gt)) = type_argument_span(text.as_bytes(), view.range(i).start) else {
        return Vec::new();
    };
    if text[lt..=gt].contains('`') || with_type_arguments(text, lt, gt, |_| ()).is_none() {
        return Vec::new();
    }
    let hidden: Vec<u8> = text.as_bytes()[lt..=gt].iter().map(|&b| if b.is_ascii_whitespace() { b } else { b' ' }).collect();
    change(&view.text, lt..gt + 1, &hidden)
}

/// Whether a `>` and a template can stand in `text`: a cheap look that spares lexing most files.
pub(super) fn may_have_type_arguments(text: &str) -> bool {
    text.match_indices('`').any(|(tick, _)| type_argument_span(text.as_bytes(), tick).is_some())
}

/// The offsets of the `<` and `>` of a type argument list that ends right before the backtick at `tick`.
fn type_argument_span(bytes: &[u8], tick: usize) -> Option<(usize, usize)> {
    let gt = bytes[..tick].iter().rposition(|b| !b.is_ascii_whitespace())?;
    if bytes[gt] != b'>' || (gt > 0 && bytes[gt - 1] == b'=') {
        return None;
    }
    let lt = matching_open(bytes, gt)?;
    let before = bytes[..lt].iter().rev().find(|b| !b.is_ascii_whitespace())?;
    let callee = before.is_ascii_alphanumeric() || matches!(before, b'_' | b'$' | b')' | b']');
    callee.then_some((lt, gt))
}

/// The `<` that closes with the `>` at `gt`, counting nested `<...>` and skipping the `>` of `=>`.
fn matching_open(bytes: &[u8], gt: usize) -> Option<usize> {
    let mut depth: usize = 0;
    for at in (gt.saturating_sub(REACH)..gt).rev() {
        match bytes[at] {
            b'>' if at == 0 || bytes[at - 1] != b'=' => depth += 1,
            b'<' if depth == 0 => return Some(at),
            b'<' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The backslash of each escape of the string or template text at token `i` that no untagged
/// template allows, written `_`: `\u` and `\x` without their digits, `\0` before a digit, `\1` to
/// `\9`. A tagged template reads such text as it is, tree-sitter rejects it. Elsewhere the change
/// is harmless: the builder reads every literal from the original text.
pub(super) fn template_escapes(view: &View, i: usize) -> Vec<Edit> {
    let token = &view.code.tokens[i];
    if !matches!(token.kind, Kind::TemplateStringAtom | Kind::TemplateStringEscapeAtom | Kind::StringLiteral) {
        return Vec::new();
    }
    let range = view.range(i);
    let bytes = view.text.as_bytes();
    let mut edits = Vec::new();
    let mut at = range.start;
    while at < range.end {
        if bytes[at] != b'\\' {
            at += 1;
            continue;
        }
        if invalid_escape(&bytes[at + 1..]) {
            edits.push(write(at, "_"));
        }
        at += 2;
    }
    edits
}

/// Whether the text after a backslash starts an escape that an untagged template rejects.
fn invalid_escape(rest: &[u8]) -> bool {
    let hex = |b: &u8| b.is_ascii_hexdigit();
    match rest.first() {
        Some(b'u') => match rest.get(1) {
            Some(b'{') => {
                let digits = rest[2..].iter().take_while(|b| hex(b)).count();
                digits == 0 || rest.get(2 + digits) != Some(&b'}')
            }
            _ => rest.len() < UNICODE_ESCAPE_LEN || !rest[1..UNICODE_ESCAPE_LEN].iter().all(hex),
        },
        Some(b'x') => rest.len() < HEX_ESCAPE_LEN || !rest[1..HEX_ESCAPE_LEN].iter().all(hex),
        Some(b'0') => rest.get(1).is_some_and(u8::is_ascii_digit),
        Some(b'1'..=b'9') => true,
        _ => false,
    }
}
