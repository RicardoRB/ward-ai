//! Classifies token text for the layout: brackets, words and operands.

/// Words after which a brace opens an object literal rather than a block.
pub(super) const OBJECT_KEYWORDS: [&str; 19] = [
    "return",
    "typeof",
    "delete",
    "case",
    "yield",
    "await",
    "in",
    "of",
    "new",
    "throw",
    "default",
    "import",
    "export",
    "instanceof",
    "type",
    "const",
    "let",
    "var",
    "function",
];

/// Whether a comma after this token ends a value: a comma after another comma or an opener is an
/// array hole.
pub(super) fn ends_value(before: &str) -> bool {
    before != "," && !is_opener(before)
}

/// Whether the text opens a parenthesis, a square bracket or a brace.
pub(super) fn is_opener(text: &str) -> bool {
    matches!(text, "(" | "[" | "{")
}

/// Whether the text closes a parenthesis, a square bracket or a brace.
pub(super) fn is_closer(text: &str) -> bool {
    matches!(text, ")" | "]" | "}")
}

/// Whether the text is an identifier or a keyword.
pub(super) fn is_word(text: &str) -> bool {
    let Some(first) = text.chars().next() else {
        return false;
    };
    let start = first.is_alphabetic() || first == '_' || first == '$';
    start
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// Whether the text is one of [`OBJECT_KEYWORDS`].
pub(super) fn is_object_keyword(text: &str) -> bool {
    OBJECT_KEYWORDS.contains(&text)
}

/// Whether the text ends an operand, so that a following sign is binary: a value, a name that is
/// not a keyword, or a closing parenthesis or bracket.
pub(super) fn is_operand(text: &str) -> bool {
    let Some(first) = text.chars().next() else {
        return false;
    };
    if first.is_ascii_digit() || matches!(first, '"' | '\'' | '`') {
        return true;
    }
    if is_word(text) {
        return !is_object_keyword(text);
    }
    text == ")" || text == "]"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_operands_and_brackets_are_classified() {
        assert!(is_word("$a_1"));
        assert!(!is_word("1a"));
        assert!(!is_word(""));
        assert!(is_operand("1"));
        assert!(is_operand("x"));
        assert!(!is_operand("return"));
        assert!(is_operand(")"));
        assert!(!is_operand("("));
        assert!(!is_operand(""));
        assert!(ends_value("a"));
        assert!(!ends_value(","));
        assert!(!ends_value("["));
        assert!(is_closer("}"));
    }
}
