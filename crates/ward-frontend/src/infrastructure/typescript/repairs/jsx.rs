//! Repairs for JavaScript that tree-sitter-javascript rejects: JSX that the ANTLR JSX lexer keeps
//! as text or reads as a name, Flow hook declarations and TypeScript modifiers before a class
//! member. The builder reads all of it from the original text.

use super::edits::write;
use super::view::View;
use ward_frontend_core::infrastructure::repair::Edit;
use crate::infrastructure::typescript::flow::kind::{self, Kind};

/// A JSX attribute or tag name at token `i` that is a JavaScript keyword (`for`, `default`),
/// written as as many `x` characters: tree-sitter-javascript lexes such a name as the keyword and
/// fails, while the ANTLR JSX lexer reads it as a `JsxIdentifier`.
pub(super) fn keyword_jsx_name(view: &View, i: usize) -> Vec<Edit> {
    let token = &view.code.tokens[i];
    if token.kind != Kind::JsxIdentifier || kind::word_kind(&token.text, true) == Kind::Identifier {
        return Vec::new();
    }
    let range = view.range(i);
    vec![write(range.start, &"x".repeat(range.len()))]
}

/// Each `&` of the JSX text or attribute string at token `i` that does not start a reference
/// tree-sitter reads (`&#` and at most five digits, `&#x` and at most six hex digits, or a name,
/// then `;`), written `x`: tree-sitter fails on `&#128276;` and on an attribute value that ends in
/// `&`, while the ANTLR JSX lexer keeps every `&` in the text or the string.
pub(super) fn bare_ampersands(view: &View, i: usize) -> Vec<Edit> {
    let token = &view.code.tokens[i];
    if !matches!(token.kind, Kind::JsxText | Kind::JsxStringLiteral) {
        return Vec::new();
    }
    let chars = &view.chars[..token.stop];
    (token.start..token.stop)
        .filter(|&at| chars[at] == '&' && !character_reference(&chars[at + 1..]))
        .map(|at| write(view.byte(at), "x"))
        .collect()
}

/// Each raw `>` and `}` of the JSX text at token `i`, written `x`: tree-sitter rejects them, while
/// Babel and the ANTLR JSX lexer (`~[{<]+`) keep them in the text (`<p>a -> b</p>`). Only
/// JavaScript is repaired this way; TSX keeps them as syntax errors, as tsc does.
pub(super) fn raw_closers(view: &View, i: usize) -> Vec<Edit> {
    let token = &view.code.tokens[i];
    if token.kind != Kind::JsxText {
        return Vec::new();
    }
    (token.start..token.stop)
        .filter(|&at| matches!(view.chars[at], '>' | '}'))
        .map(|at| write(view.byte(at), "x"))
        .collect()
}

/// What tree-sitter reads in place of the start of `hook useName(`.
const HOOK_AS_FUNCTION: &str = "function ";

/// `hook useNa` of the Flow hook declaration at token `i`, written `function `, so tree-sitter
/// reads a function declaration named by the rest of the name; the builder reads `hook` and the
/// whole name from the original text (see `js_function_declaration`). The ANTLR grammar has a
/// `hookDeclaration` alternative that tree-sitter lacks. A name too short to leave a character
/// after `function ` stays a syntax error.
pub(super) fn hook_declaration(view: &View, i: usize) -> Vec<Edit> {
    let code = &view.code;
    if code.text(i) != "hook" || i + 2 >= code.tokens.len() {
        return Vec::new();
    }
    let (name, open) = (&code.tokens[i + 1], &code.tokens[i + 2]);
    let starts_statement = i == 0 || code.on_new_line(i) || matches!(code.before(i, 1), ";" | "{" | "}" | "export" | "default");
    let declaration = name.kind == Kind::Identifier && !code.on_new_line(i + 1) && open.kind == Kind::OpenParen;
    let range = view.byte(code.tokens[i].start)..view.byte(name.stop);
    if !(starts_statement && declaration && range.len() > HOOK_AS_FUNCTION.len()) {
        return Vec::new();
    }
    vec![write(range.start, HOOK_AS_FUNCTION)]
}

/// The most digits and letters an HTML character reference holds, by form: `&#x…;`, `&#…;` and `&name;`.
const MAX_HEX_REFERENCE_DIGITS: usize = 6;
const MAX_DECIMAL_REFERENCE_DIGITS: usize = 5;
const MAX_NAMED_REFERENCE_LETTERS: usize = 30;

/// Tells whether `after`, the characters after a `&`, starts with the rest of a character
/// reference as tree-sitter-javascript's `html_character_reference` reads it.
fn character_reference(after: &[char]) -> bool {
    let run = |from: usize, test: fn(&char) -> bool| {
        after.get(from..).map_or(0, |rest| rest.iter().take_while(|c| test(c)).count())
    };
    let ends_at = |at: usize| after.get(at) == Some(&';');
    match after.first() {
        Some('#') if matches!(after.get(1), Some('x' | 'X')) => {
            let digits = run(2, char::is_ascii_hexdigit);
            (1..=MAX_HEX_REFERENCE_DIGITS).contains(&digits) && ends_at(2 + digits)
        }
        Some('#') => {
            let digits = run(1, char::is_ascii_digit);
            (1..=MAX_DECIMAL_REFERENCE_DIGITS).contains(&digits) && ends_at(1 + digits)
        }
        _ => {
            let letters = run(0, char::is_ascii_alphabetic);
            (1..=MAX_NAMED_REFERENCE_LETTERS).contains(&letters) && ends_at(letters)
        }
    }
}

/// The TypeScript modifiers that the ANTLR JavaScript grammar reads as a field of their own when a
/// class member follows them on the same line.
const TYPESCRIPT_MODIFIERS: [&str; 7] = ["private", "public", "protected", "readonly", "abstract", "declare", "override"];

/// A line break after each TypeScript modifier of the class member that starts with token `i`, so
/// tree-sitter-javascript reads class fields, as the ANTLR grammar does.
pub(super) fn modifier_line_break(view: &View, i: usize) -> Vec<Edit> {
    if i > 0 && modifies(view, i - 1) {
        return Vec::new();
    }
    (i..view.code.tokens.len())
        .take_while(|&at| modifies(view, at))
        .map(|at| write(view.end(at), "\n"))
        .collect()
}

/// Whether token `at` is a modifier that a name follows on the same line.
fn modifies(view: &View, at: usize) -> bool {
    let code = &view.code;
    if !TYPESCRIPT_MODIFIERS.contains(&code.text(at)) || at + 1 >= code.tokens.len() {
        return false;
    }
    let gap = &view.text[view.end(at)..view.range(at + 1).start];
    let named = code.text(at + 1).starts_with(|c: char| c.is_alphabetic() || matches!(c, '_' | '$' | '#'));
    named && !gap.is_empty() && gap.bytes().all(|c| c == b' ' || c == b'\t')
}
