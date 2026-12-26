//! What tree-sitter 0.23 cannot read around tagged templates: type arguments before the template
//! (``tag<T>`x` ``) and the escapes that only a tagged template allows (``String.raw`C:\users` ``).
//!
//! Both repairs keep every byte offset: the parse text hides the words, the builder reads them
//! from the original text.

use tree_sitter::{Node, Parser};

/// `uXXXX` and `xNN`: the letter and the digits of an escape after the backslash.
const UNICODE_ESCAPE_LEN: usize = 5;
const HEX_ESCAPE_LEN: usize = 3;

/// How far back from a `>` the matching `<` is searched.
const REACH: usize = 1000;

/// Returns the text with each type argument list that stands right before a template (`<T>` of
/// ``tag<T>`x` ``) overwritten by spaces, so tree-sitter reads a call with a template argument.
/// TypeScript reads these tokens as type arguments whenever they parse as such, so the list is
/// hidden only when it does (see `with_type_arguments`). The builder reads the list again from the
/// original text (see `push_hidden_type_arguments`).
pub(super) fn mask_type_arguments(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Option<Vec<u8>> = None;
    for (tick, _) in text.match_indices('`') {
        let Some((lt, gt)) = type_argument_span(bytes, tick) else {
            continue;
        };
        if text[lt..=gt].contains('`') || with_type_arguments(text, lt, gt, |_| ()).is_none() {
            continue;
        }
        let hidden = out.get_or_insert_with(|| bytes.to_vec());
        for b in &mut hidden[lt..=gt] {
            if !b.is_ascii_whitespace() {
                *b = b' ';
            }
        }
    }
    out.and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| text.to_owned())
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

/// Parses the type argument list `text[lt..=gt]` alone, as `_<...>()` at the same offsets, and calls
/// `use_node` with its `type_arguments` node while the tree lives. `None` when it is no type
/// argument list.
pub(super) fn with_type_arguments<R>(
    text: &str,
    lt: usize,
    gt: usize,
    use_node: impl FnOnce(Node) -> R,
) -> Option<R> {
    if lt == 0 {
        return None;
    }
    let source = text.as_bytes();
    let mut probe: Vec<u8> = source[..=gt]
        .iter()
        .map(|b| if matches!(b, b'\n' | b'\r') { *b } else { b' ' })
        .collect();
    probe[lt - 1] = b'_';
    probe[lt..=gt].copy_from_slice(&source[lt..=gt]);
    probe.extend_from_slice(b"();");
    let probe = String::from_utf8(probe).ok()?;
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into())
        .ok()?;
    let tree = parser.parse(&probe, None)?;
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }
    let call = root.named_child(0)?.named_child(0)?;
    let arguments = call.child_by_field_name("type_arguments")?;
    Some(use_node(arguments))
}

/// Returns the text with the backslash of each escape that no untagged template allows overwritten
/// by `_`: `\u` and `\x` without their digits, `\0` before a digit, `\1` to `\9`. A tagged template
/// reads such text as it is, tree-sitter rejects it. Elsewhere the change is harmless: the
/// builder reads every literal from the original text.
pub(super) fn mask_template_escapes(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = bytes.to_vec();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] != b'\\' {
            at += 1;
            continue;
        }
        if invalid_escape(&bytes[at + 1..]) {
            out[at] = b'_';
        }
        at += 2;
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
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
