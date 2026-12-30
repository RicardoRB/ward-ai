//! Classifies Swift tokens by their text for spacing, as `SwiftTokens` does. A token that ends an
//! operand is an identifier that is not a keyword, a literal, a closing bracket or a postfix `?` or
//! `!`. The lexer splits one operator into adjacent tokens (`&&`, `->`), so an adjacent pair is
//! read as one operator.

use super::source::{Source, Tk};

/// Keywords that introduce an expression or a clause; an operand never ends with one.
pub(super) const KEYWORDS: &[&str] = &[
    "if", "guard", "while", "for", "switch", "return", "in", "case", "let", "var", "else", "throw",
    "try", "is", "as", "do", "catch", "where", "defer", "repeat",
];

/// Postfix operators that can follow an operand.
pub(super) const POSTFIX: &[&str] = &["?", "!"];

const BINARY: &[&str] = &[
    "=", "==", "!=", "===", "!==", "<=", ">=", "&&", "||", "??", "+", "-", "*", "/", "%", "&", "|",
    "^", "+=", "-=", "*=", "/=", "%=", "->",
];

const MARKED_KEYWORDS: &[&str] = &["as", "try"];
const PREFIX_CAPABLE: &[&str] = &["+", "-", "&", "~", "!"];

pub(super) fn is_operator_text(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| "=<>!&|^~+*/%?.-".contains(c))
}

/// `[$]?[\p{L}\p{N}_]+|[0-9][\p{L}\p{N}_.]*|`[^`]+``
fn is_word(text: &str) -> bool {
    let word = |c: char| c.is_alphabetic() || c.is_numeric() || c == '_';
    let plain = text.strip_prefix('$').unwrap_or(text);
    let backticked = text.len() > 2
        && text.starts_with('`')
        && text.ends_with('`')
        && !text[1..text.len() - 1].contains('`');
    (!plain.is_empty() && plain.chars().all(word))
        || (text.starts_with(|c: char| c.is_ascii_digit())
            && text.chars().all(|c| word(c) || c == '.'))
        || backticked
}

/// Two adjacent tokens that are one operator and must stay joined.
pub(super) fn is_glued_operator(previous: &Tk, text: &str) -> bool {
    let prev = previous.text.as_str();
    if !is_operator_text(prev) || !is_operator_text(text) {
        return false;
    }
    !POSTFIX.contains(&prev) || BINARY.contains(&format!("{prev}{text}").as_str())
}

/// The `>` that closes generic arguments right after a `?` or `!`, as in `Set<Int?>`.
pub(super) fn closes_after_mark(previous: &Tk, text: &str) -> bool {
    text == ">" && POSTFIX.contains(&previous.text.as_str())
}

pub(super) fn is_operand_end(src: &Source, token: Option<&Tk>) -> bool {
    let Some(token) = token else {
        return false;
    };
    let text = token.text.as_str();
    (is_word(text) && !KEYWORDS.contains(&text))
        || text.starts_with('"')
        || matches!(text, ")" | "]")
        || is_postfix_mark(src, token)
}

fn is_postfix_mark(src: &Source, token: &Tk) -> bool {
    if !POSTFIX.contains(&token.text.as_str()) || token.start == 0 {
        return false;
    }
    // The second `?` of `??` is part of the operator, not a mark on an operand.
    let before = src.char_at(token.start - 1);
    !before.is_whitespace() && before != '?'
}

pub(super) fn is_prefix(src: &Source, before: Option<&Tk>, operator: &Tk) -> bool {
    PREFIX_CAPABLE.contains(&operator.text.as_str())
        // An operator with a space after it is binary, as in `} + other`.
        && !src.char_at(operator.stop + 1).is_whitespace()
        && !has_left_operand(src, before)
        && !is_adjacent_operator(before, operator)
        && !is_keyword_mark(before, operator)
}

pub(super) fn is_keyword_mark(before: Option<&Tk>, mark: &Tk) -> bool {
    before.is_some_and(|before| {
        POSTFIX.contains(&mark.text.as_str())
            && MARKED_KEYWORDS.contains(&before.text.as_str())
            && before.stop + 1 == mark.start
    })
}

pub(super) fn is_binary_at(src: &Source, before: Option<&Tk>, operator: &str) -> bool {
    BINARY.contains(&operator)
        && (!PREFIX_CAPABLE.contains(&operator) || has_left_operand(src, before))
}

/// Whether the token before an operator ends its left operand. `await` is a word but introduces
/// the operand after it, as in `await !done`.
fn has_left_operand(src: &Source, before: Option<&Tk>) -> bool {
    is_operand_end(src, before) && before.is_none_or(|token| token.text != "await")
}

pub(super) fn ends_binary(src: &Source, before: Option<&Tk>, previous: &Tk) -> bool {
    (is_adjacent_operator(before, previous)
        && before.is_some_and(|b| BINARY.contains(&format!("{}{}", b.text, previous.text).as_str())))
        || is_binary_at(src, before, &previous.text)
}

pub(super) fn ends_range(before: Option<&Tk>, previous: &Tk) -> bool {
    is_adjacent_operator(before, previous)
        && before.is_some_and(|b| b.text == ".")
        && matches!(previous.text.as_str(), "." | "<")
}

/// Whether the `...` that ends at `last` touches the operand before it, as in `0... {`: with a
/// space after it, it is a postfix operator, and without one it would be a binary one.
pub(super) fn is_postfix_range(src: &Source, last: &Tk) -> bool {
    let Some(before) = last.stop.checked_sub("...".len()) else {
        return false;
    };
    last.text == "." && !src.char_at(before).is_whitespace() && !matches!(src.char_at(before), '(' | '[' | ',')
}

pub(super) fn has_no_left_operand(src: &Source, before: Option<&Tk>, previous: &Tk) -> bool {
    let first = match before {
        Some(b) if is_adjacent_operator(before, previous) => b,
        _ => previous,
    };
    if first.start == 0 {
        return true;
    }
    matches!(src.char_at(first.start - 1), '(' | ',')
}

pub(super) fn starts_dot_operator(src: &Source, dot: &Tk) -> bool {
    let after = src.char_at(dot.stop + 1);
    after != '.' && after != '\0' && is_operator_text(&after.to_string())
}

/// The first dot of a `...` or `..<` that a member starting with a dot follows (`.min ... .max`): the
/// operator keeps a space on both sides, or the member would turn it into a postfix operator.
pub(super) fn starts_range_before_member(src: &Source, dot: &Tk) -> bool {
    let at = dot.start;
    if src.char_at(at) != '.' || src.char_at(at + 1) != '.' || !matches!(src.char_at(at + 2), '.' | '<') {
        return false;
    }
    let mut next = at + "...".len();
    while src.char_at(next).is_whitespace() {
        next += 1;
    }
    src.char_at(next) == '.'
}

fn is_adjacent_operator(before: Option<&Tk>, token: &Tk) -> bool {
    before.is_some_and(|b| b.stop + 1 == token.start && is_operator_text(&b.text))
}
