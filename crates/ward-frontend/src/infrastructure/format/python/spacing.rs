//! Decides whether two neighbouring Python tokens on one line are separated by a space. Only
//! spaces change: the decision never adds or removes a token.

use super::entries::{Entry, Kind};
use super::frame::Frame;

const OPENERS: [&str; 3] = ["(", "[", "{"];
const CLOSERS: [&str; 3] = [")", "]", "}"];
const BEFORE_NO_SPACE: [&str; 3] = [",", ";", ":"];
const AFTER_SPACE: [&str; 2] = [",", ";"];
const LITERALS: [&str; 3] = ["True", "False", "None"];
const KEYWORDS: &[&str] = &[
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
    "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda",
    "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];
const OPERATORS: &[&str] = &[
    "=", "+=", "-=", "*=", "/=", "//=", "%=", "**=", ">>=", "<<=", "&=", "|=", "^=", "@=", ":=",
    "->", "==", "!=", "<", ">", "<=", ">=", "+", "-", "*", "/", "//", "%", "**", "<<", ">>", "&",
    "|", "^", "@", "~",
];
const UNARY_CAPABLE: [&str; 5] = ["+", "-", "*", "**", "~"];
const DECORATOR: &str = "@";
const COLON: &str = ":";
const DOT: &str = ".";
const EQUALS: &str = "=";
const IMPORT: &str = "import";
const FROM: &str = "from";

/// Whether a token closes a bracket.
pub(super) fn is_closer(text: &str) -> bool {
    CLOSERS.contains(&text)
}

/// Whether a token opens a bracket.
pub(super) fn is_opener(text: &str) -> bool {
    OPENERS.contains(&text)
}

/// Whether an opening square bracket starts a subscript, which follows a value.
pub(super) fn is_subscript(opener: &str, previous: Option<&Entry>) -> bool {
    opener == "[" && is_value_end(previous)
}

/// Whether an opening square bracket after `class Name`, `def name` or `type Name` starts type
/// parameters, so that the colon of a bound takes a space, unlike the colon of a slice.
pub(super) fn is_type_parameters(before_previous: Option<&Entry>) -> bool {
    before_previous.is_some_and(|entry| matches!(entry.text.as_str(), "class" | "def" | "type"))
}

/// Whether a token ends a value, so that a following bracket is a call or a subscript.
pub(super) fn is_value_end(entry: Option<&Entry>) -> bool {
    let Some(entry) = entry else {
        return false;
    };
    let text = entry.text.as_str();
    if is_closer(text) || LITERALS.contains(&text) {
        return true;
    }
    entry.kind == Kind::Token
        && match entry.token_type.as_str() {
            "NUMBER" | "STRING" => true,
            "NAME" => !KEYWORDS.contains(&text),
            _ => false,
        }
}

fn is_operator(text: &str) -> bool {
    OPERATORS.contains(&text)
}

/// Whether an operator is a prefix operator, such as a sign or a star argument.
fn is_unary(before: Option<&Entry>, operator: &str) -> bool {
    if operator == DECORATOR {
        return before.is_none();
    }
    UNARY_CAPABLE.contains(&operator) && !is_value_end(before)
}

/// Whether a space goes between two tokens of one line.
pub(super) fn space(before_previous: Option<&Entry>, previous: &Entry, next: &Entry, frame: &Frame) -> bool {
    let (prev, next_text) = (previous.text.as_str(), next.text.as_str());
    if frame.is_parenthesis() && (prev == EQUALS || next_text == EQUALS) {
        return frame.annotated();
    }
    punctuation_space(prev, next_text, frame)
        .unwrap_or_else(|| operator_space(before_previous, previous, next))
}

/// The spaces next to brackets and separators; none when operators decide.
fn punctuation_space(prev: &str, next: &str, frame: &Frame) -> Option<bool> {
    if is_closer(next) || OPENERS.contains(&prev) || BEFORE_NO_SPACE.contains(&next) {
        return Some(false);
    }
    if AFTER_SPACE.contains(&prev) {
        return Some(true);
    }
    (prev == COLON).then(|| !frame.subscript())
}

fn operator_space(before_previous: Option<&Entry>, previous: &Entry, next: &Entry) -> bool {
    if is_operator(&previous.text) && is_unary(before_previous, &previous.text) {
        return false;
    }
    is_operator(&next.text) && !is_unary(Some(previous), &next.text)
        || space_around(previous, &next.text)
}

fn space_around(previous: &Entry, next: &str) -> bool {
    let prev = previous.text.as_str();
    if is_operator(prev) {
        return true;
    }
    if prev == DOT {
        return next == IMPORT;
    }
    if next == DOT {
        return prev == FROM;
    }
    !OPENERS.contains(&next) || !is_value_end(Some(previous))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: &str, text: &str) -> Entry {
        Entry {
            kind: Kind::Token,
            token_type: kind.into(),
            text: text.into(),
            start: 0,
            stop: 0,
            line: 1,
            column: 0,
            own_line: false,
        }
    }

    fn name(text: &str) -> Entry {
        entry("NAME", text)
    }

    fn symbol(text: &str) -> Entry {
        entry(&format!("'{text}'"), text)
    }

    #[test]
    fn brackets_and_separators_decide_first() {
        let root = Frame::root();
        assert!(!space(None, &name("f"), &symbol(")"), &root));
        assert!(!space(None, &symbol("("), &name("a"), &root));
        assert!(!space(None, &name("a"), &symbol(","), &root));
        assert!(space(None, &symbol(","), &name("b"), &root));
        assert!(space(None, &symbol(":"), &name("b"), &root));
        assert!(!space(None, &symbol(":"), &name("b"), &Frame::bracket("[", true)));
    }

    #[test]
    fn a_default_value_takes_spaces_only_after_an_annotation() {
        let mut frame = Frame::bracket("(", false);
        assert!(!space(None, &name("a"), &symbol("="), &frame));
        frame.mark(":");
        assert!(space(None, &name("a"), &symbol("="), &frame));
        assert!(space(None, &symbol("="), &name("1"), &frame));
    }

    #[test]
    fn operators_take_spaces_unless_they_are_unary() {
        let root = Frame::root();
        assert!(space(None, &name("a"), &symbol("+"), &root));
        assert!(space(Some(&name("a")), &symbol("+"), &name("b"), &root));
        assert!(!space(Some(&symbol("=")), &symbol("-"), &name("b"), &root));
        assert!(space(None, &symbol("="), &symbol("-"), &root));
        assert!(!space(None, &symbol("@"), &name("dec"), &root));
        assert!(space(Some(&name("x")), &symbol("@"), &name("dec"), &root));
        assert!(!space(None, &symbol("~"), &name("x"), &root));
    }

    #[test]
    fn dots_and_calls_stay_tight() {
        let root = Frame::root();
        assert!(!space(None, &name("a"), &symbol("."), &root));
        assert!(!space(None, &symbol("."), &name("b"), &root));
        assert!(!space(None, &name("f"), &symbol("("), &root));
        assert!(space(None, &symbol("."), &symbol("import"), &root));
        assert!(space(None, &symbol("from"), &symbol("."), &root));
        assert!(space(None, &symbol("return"), &symbol("("), &root));
    }

    #[test]
    fn value_ends_and_subscripts_follow_the_token_kind() {
        assert!(is_value_end(Some(&name("x"))) && !is_value_end(Some(&name("if"))));
        assert!(is_value_end(Some(&entry("NUMBER", "1"))) && is_value_end(Some(&entry("STRING", "'a'"))));
        assert!(is_value_end(Some(&symbol("True"))) && is_value_end(Some(&symbol(")"))));
        assert!(!is_value_end(Some(&symbol("+"))) && !is_value_end(None));
        assert!(is_subscript("[", Some(&name("x"))) && !is_subscript("(", Some(&name("x"))));
        assert!(!is_subscript("[", None));
        assert!(is_type_parameters(Some(&symbol("class"))) && is_type_parameters(Some(&name("type"))));
        assert!(!is_type_parameters(Some(&name("x"))) && !is_type_parameters(None));
        assert!(is_opener("{") && is_closer("}") && !is_opener("}"));
    }
}
