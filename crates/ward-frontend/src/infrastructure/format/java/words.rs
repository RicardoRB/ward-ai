//! Token-text predicates the Java spacing rules share: words, literals, types and casts.

use super::atoms::Atom;

pub(super) const KEYWORD_PAREN: [&str; 9] = [
    "if",
    "for",
    "while",
    "switch",
    "catch",
    "synchronized",
    "try",
    "return",
    "throw",
];
pub(super) const PRIMITIVES: [&str; 9] = [
    "int", "long", "short", "byte", "char", "boolean", "double", "float", "void",
];
const RESERVED: [&str; 45] = [
    "abstract",
    "assert",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "else",
    "enum",
    "extends",
    "final",
    "finally",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "interface",
    "native",
    "new",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "try",
    "volatile",
    "while",
    "yield",
    "true",
    "false",
    "null",
];
const OPERAND_WORDS: [&str; 5] = ["this", "super", "true", "false", "null"];
const TYPE_SYMBOLS: [&str; 8] = [".", "<", ">", ",", "[", "]", "?", "&"];
const TYPE_WORDS: [&str; 2] = ["extends", "super"];

fn first_char(text: &str) -> Option<char> {
    text.chars().next()
}

pub(super) fn is_word(text: &str) -> bool {
    first_char(text).is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
}

pub(super) fn is_literal(text: &str) -> bool {
    first_char(text).is_some_and(|c| c.is_ascii_digit() || c == '"' || c == '\'')
}

/// A name, including `this`, `super` and the literals.
pub(super) fn is_identifier(atom: &Atom) -> bool {
    let text = atom.text.as_str();
    is_word(text) && (!RESERVED.contains(&text) || OPERAND_WORDS.contains(&text))
}

/// A token that can begin an operand, so a cast before it is a cast.
pub(super) fn starts_operand(atom: &Atom) -> bool {
    let text = atom.text.as_str();
    is_literal(text) || is_identifier(atom) || matches!(text, "new" | "(" | "!" | "~")
}

pub(super) fn is_type_token(atom: &Atom) -> bool {
    let text = atom.text.as_str();
    (is_word(text)
        && (!RESERVED.contains(&text) || PRIMITIVES.contains(&text) || TYPE_WORDS.contains(&text)))
        || TYPE_SYMBOLS.contains(&text)
}

pub(super) fn is_sign(atom: &Atom) -> bool {
    matches!(atom.text.as_str(), "+" | "-")
}

/// Whether the tokens strictly between two parentheses can only be a type.
pub(super) fn cast_content_is_type(codes: &[&Atom], open: usize, close: usize) -> bool {
    codes[open + 1..close].iter().all(|atom| is_type_token(atom))
}

/// The index of the parenthesis that closes the one at `open`.
pub(super) fn matching_close(codes: &[&Atom], open: usize) -> Option<usize> {
    let mut depth = 0_i32;
    for (i, atom) in codes.iter().enumerate().skip(open) {
        match atom.text.as_str() {
            "(" => depth += 1,
            ")" => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

pub(super) fn follows_keyword_paren(codes: &[&Atom], index: Option<usize>) -> bool {
    index.is_some_and(|i| KEYWORD_PAREN.contains(&codes[i].text.as_str()))
}
