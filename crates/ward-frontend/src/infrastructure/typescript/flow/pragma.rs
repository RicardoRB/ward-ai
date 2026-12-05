//! Finds the `@flow` pragma in the header comments of a file, as `FlowPragma` does.

const PRAGMA: &str = "@flow";

/// Java's `Character.isWhitespace`.
fn is_java_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{1c}'..='\u{1f}'
    ) || c.is_whitespace() && !matches!(c, '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}')
}

/// Tells whether a comment before the first code carries `@flow`.
pub(super) fn marked(text: &str) -> bool {
    let mut at = 0;
    loop {
        at += text[at..]
            .char_indices()
            .find(|&(_, c)| !is_java_whitespace(c))
            .map_or(text.len() - at, |(i, _)| i);
        let Some(end) = header_end(text, at) else {
            return false;
        };
        if has_pragma(&text[at..end]) {
            return true;
        }
        at = end;
    }
}

/// `@flow(?![\w-])` within the region: the region's end stops the lookahead.
fn has_pragma(region: &str) -> bool {
    region.match_indices(PRAGMA).any(|(i, _)| {
        !region[i + PRAGMA.len()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    })
}

/// The end of the comment or hashbang line at `at`, or `None` when code starts there.
fn header_end(text: &str, at: usize) -> Option<usize> {
    let rest = &text[at..];
    if rest.starts_with("//") || rest.starts_with("#!") {
        return Some(rest.find('\n').map_or(text.len(), |i| at + i));
    }
    if let Some(body) = rest.strip_prefix("/*") {
        return Some(body.find("*/").map_or(text.len(), |i| at + 2 + i + 2));
    }
    None
}
