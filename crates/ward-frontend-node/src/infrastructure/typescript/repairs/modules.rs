//! Repairs for module syntax that tree-sitter does not read: import attributes on a re-export (and
//! `assert` in JavaScript), the `defer` and `source` phases of an import, and a line break between
//! `export` and `default`. The builder reads the hidden words and comments from the original text
//! (see `hidden_attributes` and `hidden_word`).

use super::edits::change;
use super::view::View;
use ward_frontend_core::infrastructure::repair::Edit;
use std::ops::Range;

const EXPORT: &str = "export";
/// The length of `//`, `/*` and `*/`.
const COMMENT_SIGN: usize = 2;
/// The length of `/**/`: a shorter line comment has no room to become a block comment.
const SHORTEST_BLOCK_COMMENT: usize = 4;

/// The phases of an import, as in `import defer * as ns` and `import.source("m")`.
const PHASES: [&str; 2] = ["defer", "source"];

/// The attribute clause `with {…}` or `assert {…}` that starts at token `i`, blanked.
pub(super) fn import_attributes(view: &View, i: usize) -> Vec<Edit> {
    let word = view.code.text(i);
    if word != "with" && word != "assert" {
        return Vec::new();
    }
    let at = view.range(i).start;
    clause_end(&view.words, at, word).map_or_else(Vec::new, |end| hide(view, at, end))
}

/// The `defer` or `source` phase of an import at token `i`, blanked.
pub(super) fn import_phase(view: &View, i: usize) -> Vec<Edit> {
    let word = view.code.text(i);
    if !PHASES.contains(&word) {
        return Vec::new();
    }
    let at = view.range(i).start;
    phase_start(&view.words, at, word).map_or_else(Vec::new, |start| hide(view, start, at + word.len()))
}

/// The line breaks between `export` at token `i` and `default` taken away, and a line comment
/// between them turned into a block comment.
pub(super) fn joined_default_export(view: &View, i: usize) -> Vec<Edit> {
    if view.code.text(i) != EXPORT {
        return Vec::new();
    }
    let Some(gap) = gap_before_default(&view.text, view.end(i)) else {
        return Vec::new();
    };
    let mut joined = view.text.as_bytes()[gap.clone()].to_vec();
    join_lines(&mut joined);
    change(&view.text, gap, &joined)
}

pub(super) fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// The places of the whole word `word` in `code`.
pub(super) fn words<'a>(code: &'a str, word: &'a str) -> impl Iterator<Item = (usize, &'a str)> {
    code.match_indices(word).filter(|(at, _)| !code[..*at].ends_with(is_word) && !code[at + word.len()..].starts_with(is_word))
}

/// `head` without the whole word `word` at its end.
pub(super) fn strip_word<'a>(head: &'a str, word: &str) -> Option<&'a str> {
    head.strip_suffix(word).filter(|rest| !rest.ends_with(|c: char| is_word(c) || c == '.'))
}

/// The end of the attribute clause `with {…}` at `at`, which follows the module string of an
/// `import` or a re-export. `assert` stands on the line of the string.
fn clause_end(code: &str, at: usize, word: &str) -> Option<usize> {
    let before = &code[..at];
    let head = before.trim_end();
    let quote = head.chars().next_back().filter(|c| matches!(c, '"' | '\''))?;
    let string = head[..head.len() - 1].rfind(quote)?;
    let keyword = code[..string].trim_end();
    let module = strip_word(keyword, "from").or_else(|| strip_word(keyword, "import"));
    let same_line = word == "with" || !before[head.len()..].contains('\n');
    let braced = code[at + word.len()..].trim_start().starts_with('{');
    (module.is_some() && same_line && braced).then(|| code[at..].find('}').map(|close| at + close + 1))?
}

/// Where the phase at `at` starts: the word itself before `*` or a binding name, or its `.` in
/// `import.defer(`. `import defer from "m"` imports a default named `defer`.
fn phase_start(code: &str, at: usize, word: &str) -> Option<usize> {
    let head = code[..at].trim_end();
    let rest = code[at + word.len()..].trim_start();
    if let Some(dot) = head.strip_suffix('.') {
        return (strip_word(dot.trim_end(), "import").is_some() && rest.starts_with('(')).then_some(dot.len());
    }
    strip_word(head, "import")?;
    let phased = if word == "defer" { rest.starts_with('*') } else { names_a_binding(rest) };
    phased.then_some(at)
}

/// Whether `rest`, after `source`, starts with a binding name: any word but the `from` of a default
/// import named `source`, which the module string follows.
fn names_a_binding(rest: &str) -> bool {
    let end = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
    let (name, after) = rest.split_at(end);
    !name.is_empty() && (name != "from" || after.trim_start().starts_with("from"))
}

/// The code and the string contents of `start..end` overwritten by spaces; comments stay.
fn hide(view: &View, start: usize, end: usize) -> Vec<Edit> {
    let code = view.words.as_bytes();
    let mut out = view.text.as_bytes()[start..end].to_vec();
    let mut quote = None;
    for (at, byte) in code.iter().copied().enumerate().take(end).skip(start) {
        let slot = &mut out[at - start];
        if (quote.is_some() || !byte.is_ascii_whitespace()) && !slot.is_ascii_whitespace() {
            *slot = b' ';
        }
        match (quote, byte) {
            (None, b'"' | b'\'') => quote = Some(byte),
            (Some(open), _) if byte == open => quote = None,
            _ => {}
        }
    }
    change(&view.text, start..end, &out)
}

/// Whether an `export` of `text` has a line break before its `default`: a cheap look that spares
/// lexing most files.
pub(super) fn may_join_default_export(text: &str) -> bool {
    text.match_indices(EXPORT).any(|(at, _)| gap_before_default(text, at + EXPORT.len()).is_some())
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
