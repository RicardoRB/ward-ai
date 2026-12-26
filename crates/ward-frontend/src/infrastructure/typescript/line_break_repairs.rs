//! Repairs for line breaks that tree-sitter reads wrongly: a missing `;` before a line that starts
//! with an operator or a bracket, and a line break between `export` and `default`. Each repair
//! overwrites blanks and comment text byte by byte, so every offset stays, and the builder reads
//! the words and the comments from the original text.

use super::module_repairs::{is_word, strip_word, words};
use super::names::{after_closing, code_view};
use std::ops::Range;
use tree_sitter::Language;

/// The characters that make tree-sitter join a line to the one before, whatever that one ends with.
const JOINED: [char; 8] = ['[', '(', '/', '`', '+', '-', '*', '<'];
const EXPORT: &str = "export";
const VERTICAL_TAB: u8 = 0x0b;
/// The length of `//`, `/*` and `*/`.
const COMMENT_SIGN: usize = 2;
/// The length of `/**/`: a shorter line comment has no room to become a block comment.
const SHORTEST_BLOCK_COMMENT: usize = 4;

/// Returns `text` with the blanks outside ASCII, such as a no-break space, that stand before a line
/// break or a comment as vertical tabs of the same length: tree-sitter ends no statement after them.
/// No repair overwrites a vertical tab, so none cuts such a blank in two.
pub(super) fn plain_line_ends(text: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    let blank = |c: char| (c.is_whitespace() || c == '\u{feff}') && !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    for (end, _) in text.match_indices(['\n', '\r', '/']) {
        let start = text[..end].trim_end_matches(blank).len();
        if !text[start..end].is_ascii() {
            out[start..end].fill(VERTICAL_TAB);
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// Returns `text` with a `;` where a declaration or an arrow function ends at a line break and
/// tree-sitter would join the next line to it. The builder drops the `;` (see `is_semicolon`).
/// `code` is the `code_view` of `text`.
pub(super) fn insert_semicolons(text: &str, code: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    let mut offset = 0;
    for line in code.split_inclusive('\n') {
        let indent = line.len() - line.trim_start().len();
        let head = code[..offset].trim_end();
        if line.trim_start().starts_with(JOINED) && (is_complete(head) || is_field_before_method(head, code[offset..].trim_start())) {
            // A comment may follow `head` at once; the `;` then goes into the indent.
            let after_head = out[head.len()].is_ascii_whitespace().then_some(head.len());
            if let Some(at) = after_head.or((indent > 0 && out[offset].is_ascii_whitespace()).then_some(offset)) {
                out[at] = b';';
            }
        }
        offset += line.len();
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// Whether `head` ends with code that no operator, call or index can continue.
fn is_complete(head: &str) -> bool {
    ends_module_declaration(head) || ends_with_unset_variable(head) || ends_with_arrow_block(head) || ends_with_type(head)
}

/// `a as T`, `a satisfies T` or `declare const a: T`: the last line ends with a type.
fn ends_with_type(head: &str) -> bool {
    let line = head.rsplit('\n').next().unwrap_or(head).trim_start();
    let name = line.trim_end_matches(is_word);
    let asserted = name.len() < line.len() && ["as", "satisfies"].iter().any(|word| strip_word(name.trim_end(), word).is_some_and(|value| !value.trim().is_empty()));
    let ambient = line.strip_prefix(EXPORT).unwrap_or(line).trim_start().strip_prefix("declare ").is_some_and(|variable| {
        let word = variable.split(|c: char| !is_word(c)).next().unwrap_or("");
        ["const", "let", "var"].contains(&word) && variable.contains(':') && !variable.contains('=')
    });
    asserted || ambient
}

/// `export {…}`, `import "m"` or `… from "m"`.
fn ends_module_declaration(head: &str) -> bool {
    if let Some(list) = head.strip_suffix('}') {
        let before = list.rfind('{').map_or("", |open| list[..open].trim_end());
        return strip_word(before, EXPORT).is_some();
    }
    let Some(quote) = head.chars().next_back().filter(|c| matches!(c, '"' | '\'')) else {
        return false;
    };
    let string = &head[..head.len() - 1];
    let before = string.rfind(quote).map_or("", |open| string[..open].trim_end());
    ["from", "import"].iter().any(|word| strip_word(before, word).is_some())
}

/// `let a`, or `var a = 1, b`: the last variable of the declaration has no value.
fn ends_with_unset_variable(head: &str) -> bool {
    let before = head.trim_end_matches(is_word);
    before.len() < head.len()
        && ["let", "var"].iter().any(|word| {
            words(before, word).last().is_some_and(|(at, _)| ends_a_list(&before[at + word.len()..]))
        })
}

/// Whether `variables`, the text between a `let` or `var` and a last name, is empty or a list that
/// goes on with that name: its brackets are closed, and its lines break after a comma.
fn ends_a_list(variables: &str) -> bool {
    let list = variables.trim();
    let count = |brackets: [char; 3]| list.matches(brackets).count();
    let closed = count(['(', '[', '{']) == count([')', ']', '}']);
    let one_statement = !list.contains(';') && list.lines().all(|line| line.trim().is_empty() || line.trim_end().ends_with(','));
    list.is_empty() || closed && one_statement
}

/// The block body of an arrow function: `=> {…}`.
fn ends_with_arrow_block(head: &str) -> bool {
    if !head.ends_with('}') {
        return false;
    }
    let mut depth = 0;
    let open = head.char_indices().rev().find(|(_, c)| {
        depth += i32::from(*c == '}') - i32::from(*c == '{');
        depth == 0
    });
    open.is_some_and(|(at, _)| head[..at].trim_end().ends_with("=>"))
}

/// Whether `head` ends with the name of a class field and `rest` starts with a method whose name is
/// computed, or with a generator method: no expression has a `{` right after its call.
fn is_field_before_method(head: &str, rest: &str) -> bool {
    let modifier = ["static", "get", "set"].iter().any(|word| strip_word(head, word).is_some());
    let name = rest.trim_start_matches('*').trim_start();
    let named = if name.starts_with('[') { after_closing(name, '[', ']') } else { Some(name.trim_start_matches(is_word)) };
    let parameters = named.map(str::trim_start).filter(|rest| rest.starts_with('('));
    let body = parameters.and_then(|list| after_closing(list, '(', ')')).is_some_and(|after| after.trim_start().starts_with('{'));
    head.ends_with(is_word) && !modifier && body
}

/// Returns `text` with each line break between `export` and `default` overwritten by a space, and
/// a line comment between them turned into a block comment. tree-sitter-javascript rejects the line
/// break, and tree-sitter-typescript reads the two words as names. Only a text that has the form is
/// parsed for its `code_view`, which tells the words from those in a comment or a string.
pub(super) fn join_default_exports(text: &str, language: &Language) -> String {
    let gaps: Vec<Range<usize>> = words(text, EXPORT).filter_map(|(at, _)| gap_before_default(text, at + EXPORT.len())).collect();
    if gaps.is_empty() {
        return text.to_owned();
    }
    let code = code_view(text, language);
    let mut out = text.as_bytes().to_vec();
    for gap in gaps {
        if strip_word(&code[..gap.start], EXPORT).is_some() {
            join_lines(&mut out[gap]);
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// The blanks and comments from `start` to the word `default`, when a line breaks in them.
fn gap_before_default(text: &str, start: usize) -> Option<Range<usize>> {
    let mut end = start;
    loop {
        let rest = &text[end..];
        let blanks = rest.len() - rest.trim_start().len();
        match blanks + comment_length(&rest.as_bytes()[blanks..]) {
            0 => break,
            length => end += length,
        }
    }
    let follows = text[end..].strip_prefix("default").is_some_and(|rest| !rest.starts_with(is_word));
    (follows && text[start..end].contains('\n')).then_some(start..end)
}

/// The length of the comment at the start of `code`, without the line break after a line comment;
/// 0 when no comment starts there.
fn comment_length(code: &[u8]) -> usize {
    if code.starts_with(b"//") {
        code.iter().position(|byte| matches!(byte, b'\n' | b'\r')).unwrap_or(code.len())
    } else if code.starts_with(b"/*") {
        let body = &code[COMMENT_SIGN..];
        body.windows(COMMENT_SIGN).position(|pair| pair == b"*/").map_or(code.len(), |close| close + SHORTEST_BLOCK_COMMENT)
    } else {
        0
    }
}

/// Puts `gap`, blanks and comments, on one line.
fn join_lines(gap: &mut [u8]) {
    let mut at = 0;
    while at < gap.len() {
        let end = at + comment_length(&gap[at..]).max(1);
        if gap[at..end].starts_with(b"//") && end - at >= SHORTEST_BLOCK_COMMENT {
            gap[at..end].fill(b' ');
            gap[at..at + COMMENT_SIGN].copy_from_slice(b"/*");
            gap[end - COMMENT_SIGN..end].copy_from_slice(b"*/");
        }
        gap[at..end].iter_mut().filter(|byte| matches!(byte, b'\n' | b'\r')).for_each(|byte| *byte = b' ');
        at = end;
    }
}
