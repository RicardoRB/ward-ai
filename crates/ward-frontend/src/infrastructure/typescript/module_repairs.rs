//! Repairs for module syntax that tree-sitter does not read: import attributes on a re-export (and
//! `assert` in JavaScript), and the `defer` and `source` phases of an import. Each repair overwrites
//! words with spaces, so every offset stays, and the builder reads them from the original text (see
//! `hidden_attributes` and `hidden_word`).

/// The phases of an import, as in `import defer * as ns` and `import.source("m")`.
const PHASES: [&str; 2] = ["defer", "source"];

/// Returns `text` with its import attribute clauses and import phases overwritten by spaces.
/// `code` is the `code_view` of `text`.
pub(super) fn mask_module_syntax(text: &str, code: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    for word in ["with", "assert"] {
        for (at, _) in words(code, word) {
            if let Some(end) = clause_end(code, at, word) {
                hide(&mut out, code, at, end);
            }
        }
    }
    for word in PHASES {
        for (at, _) in words(code, word) {
            if let Some(start) = phase_start(code, at, word) {
                hide(&mut out, code, start, at + word.len());
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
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

/// Overwrites by spaces the code and the string contents of `start..end`; comments stay.
fn hide(out: &mut [u8], code: &str, start: usize, end: usize) {
    let mut quote = None;
    for (at, byte) in code.bytes().enumerate().take(end).skip(start) {
        if (quote.is_some() || !byte.is_ascii_whitespace()) && !out[at].is_ascii_whitespace() {
            out[at] = b' ';
        }
        match (quote, byte) {
            (None, b'"' | b'\'') => quote = Some(byte),
            (Some(open), _) if byte == open => quote = None,
            _ => {}
        }
    }
}
