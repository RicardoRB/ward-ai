//! The text rules of Java `String` that the formatter relies on.

/// Whether Java's `Character.isWhitespace` holds for `c`.
pub(super) fn is_whitespace(c: char) -> bool {
    match c {
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{1c}'..='\u{1f}' | ' ' => true,
        '\u{1680}' | '\u{2000}'..='\u{2006}' | '\u{2008}'..='\u{200a}' => true,
        '\u{2028}' | '\u{2029}' | '\u{205f}' | '\u{3000}' => true,
        _ => false,
    }
}

/// Java's `String.isBlank`.
pub(super) fn is_blank(text: &str) -> bool {
    text.chars().all(is_whitespace)
}

/// Java's `String.stripTrailing`.
pub(super) fn strip_trailing(text: &str) -> &str {
    text.trim_end_matches(is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitespace_follows_java_not_unicode() {
        assert!(is_whitespace(' ') && is_whitespace('\u{1f}') && is_whitespace('\u{3000}'));
        assert!(!is_whitespace('\u{a0}') && !is_whitespace('\u{85}') && !is_whitespace('a'));
    }

    #[test]
    fn blank_and_strip_use_it() {
        assert!(is_blank("  \t") && is_blank("") && !is_blank(" \u{a0}"));
        assert_eq!(strip_trailing("x # c \t "), "x # c");
        assert_eq!(strip_trailing("x\u{a0}"), "x\u{a0}");
    }
}
