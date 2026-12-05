//! The items of directive lines, as the lexer of 0.12.x gives them. After `#`, whitespace is a
//! hidden token, so an item. A conditional directive (`#if`, `#define`, ...) reads the rest of its
//! line and drops what is hidden there. A text directive (`#pragma`, `#region`, ...) reads the rest
//! of its line as one text token. Any other directive (`#line`, `#nullable` without text) keeps each
//! whitespace run and a trailing `//` comment as items.

use super::parse::Item;
use super::roles::Role;

const CONDITIONAL: [&str; 6] = ["define", "undef", "if", "elif", "else", "endif"];
/// Keywords that start text when whitespace follows; `region` and `endregion` need none.
const TEXT_AFTER_SPACE: [&str; 4] = ["error", "warning", "pragma", "nullable"];
const TEXT: [&str; 2] = ["region", "endregion"];

/// Adds the whitespace items of every directive line of `source` to `items`, and keeps a comment
/// item in a directive line only where the lexer gives one.
pub(super) fn add_directive_items(source: &str, items: &mut Vec<Item>) {
    let mut offset = 0;
    for (index, line) in source.split_inclusive('\n').enumerate() {
        let body = line.trim_end_matches(['\n', '\r']);
        let indent = body.len() - body.trim_start_matches(is_space).len();
        let start = offset + indent;
        let inside_item = items.iter().any(|item| item.start <= start && start < item.end);
        if body[indent..].starts_with('#') && !inside_item {
            directive(source, start + 1, offset + body.len(), index + 1, items);
        }
        offset += line.len();
    }
}

/// Reads one directive from after its `#` to `end`, the end of its line.
fn directive(source: &str, from: usize, end: usize, line: usize, items: &mut Vec<Item>) {
    let after_space = from + source[from..end].len() - source[from..end].trim_start_matches(is_space).len();
    push_space(source, from, after_space, line, items);
    let rest = &source[after_space..end];
    let word_len = rest.len() - rest.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_').len();
    let word = &rest[..word_len];
    let spaced = rest[word_len..].starts_with([' ', '\t']);
    let text = TEXT.contains(&word) || TEXT_AFTER_SPACE.contains(&word) && spaced;
    // What follows the keyword: none of it is an item, except in a plain directive.
    items.retain(|item| !(item.comment && !item.skipped && item.start > after_space && item.start < end));
    if text || CONDITIONAL.contains(&word) {
        return;
    }
    let mut at = after_space + word_len;
    while at < end {
        let tail = &source[at..end];
        let c = tail.chars().next().unwrap_or(' ');
        if tail.starts_with("//") {
            push(source, at, end, line, items);
            return;
        }
        let len = if is_space(c) {
            let run = tail.len() - tail.trim_start_matches(is_space).len();
            push(source, at, at + run, line, items);
            run
        } else if c == '"' {
            tail[1..].find('"').map_or(tail.len(), |close| close + 2)
        } else {
            c.len_utf8()
        };
        at += len;
    }
}

fn push_space(source: &str, from: usize, to: usize, line: usize, items: &mut Vec<Item>) {
    if to > from {
        push(source, from, to, line, items);
    }
}

fn push(source: &str, start: usize, end: usize, line: usize, items: &mut Vec<Item>) {
    items.push(Item {
        text: source[start..end].to_owned(),
        start,
        end,
        line,
        comment: true,
        skipped: false,
        kind: "comment".to_owned(),
        role: Role::None,
        string: None,
        extra: 0,
    });
}

/// The whitespace of a directive: a space separator, tab, vertical tab or form feed.
fn is_space(c: char) -> bool {
    matches!(c, '\t' | '\u{b}' | '\u{c}') || c != '\n' && c != '\r' && c.is_whitespace() && !matches!(c, '\u{85}' | '\u{2028}' | '\u{2029}')
}
