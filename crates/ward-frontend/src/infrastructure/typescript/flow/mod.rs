//! The Flow type stripper of the 0.12.x Java frontend (`dev.ward.analysis.frontend.antlr.flow`):
//! blanks the Flow type syntax of a JavaScript text so the JavaScript parser reads the values.
//! Every removed character becomes a space and line breaks stay, so no offset, line or column of
//! the remaining code moves. Pure string to string; no I/O.

mod additions;
mod blanker;
mod brackets;
mod code;
mod declares;
mod enums;
mod functions;
mod import_specifiers;
mod keyword_types;
mod kind;
mod lexer;
mod lexer_default;
mod lexer_jsx;
mod lexer_literals;
mod loose_names;
mod marks;
mod matches;
mod pragma;
mod separators;
mod state;
mod statements;
mod stripper;
mod tokens;
mod type_primaries;
mod type_statements;
mod types;
mod words;

#[cfg(test)]
mod tests;

pub(super) use additions::parse_with_additions;
use std::collections::HashSet;

/// Tells whether the header comments of a file hold an `@flow` pragma, which is how Flow itself
/// decides to check a file.
pub(super) fn marked(text: &str) -> bool {
    pragma::marked(text)
}

/// Returns the text with its Flow type syntax blanked, marked `@flow` or not: of the same UTF-16
/// length, with the same line breaks.
pub(super) fn strip_always(text: &str) -> String {
    stripper::strip_always(text)
}

/// The byte offsets where the JavaScript lexer, with JSX on and Flow off as the parser session
/// runs it, reads a word that only strict code makes a keyword (`let` as `StrictLet`, `static`,
/// `private`, `public`, `protected`, `interface`, `package`, `implements`) as that keyword, after a
/// `'use strict'` directive.
pub(super) fn strict_words(text: &str) -> HashSet<usize> {
    let chars: Vec<char> = text.chars().collect();
    let bytes: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
    lexer::lex(&chars, false)
        .iter()
        .filter(|raw| {
            matches!(
                raw.kind,
                kind::Kind::StrictLet
                    | kind::Kind::Static
                    | kind::Kind::Private
                    | kind::Kind::Public
                    | kind::Kind::Protected
                    | kind::Kind::Interface
                    | kind::Kind::Package
                    | kind::Kind::Implements
            )
        })
        .filter_map(|raw| bytes.get(raw.start).copied())
        .collect()
}

/// Returns the text with every JSX attribute or tag name that is a JavaScript keyword (`for`,
/// `default`) overwritten by as many `x` characters: tree-sitter-javascript lexes such a name as
/// the keyword and fails, while the ANTLR JSX lexer reads it as a `JsxIdentifier`. A TypeScript
/// modifier before a class member is followed by a line break (see `break_after_modifiers`). Every
/// byte offset stays, so the tree of the result is shaped over the original text.
pub(super) fn repair_for_tree_sitter(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = chars.clone();
    for raw in lexer::lex(&chars, false) {
        if raw.kind != kind::Kind::JsxIdentifier {
            continue;
        }
        let word: String = chars[raw.start..raw.stop].iter().collect();
        if kind::word_kind(&word, true) != kind::Kind::Identifier {
            out[raw.start..raw.stop].fill('x');
        }
    }
    hide_bare_ampersands(&chars, &mut out);
    hide_raw_closers(&chars, &mut out);
    hooks_as_functions(&chars, &mut out);
    break_after_modifiers(&chars, &mut out);
    out.into_iter().collect()
}

/// Returns the text with the repairs of rare JavaScript: names that are keywords elsewhere, line
/// breaks in comments, HTML comments and wrapped assignment targets. Every byte offset stays.
pub(super) fn repair_rare_forms(text: &str) -> String {
    let chars = separators::normalize_line_breaks(&text.chars().collect::<Vec<char>>());
    let code = code::Code::of(&chars);
    let mut out = chars;
    separators::separate(&code, &mut out);
    loose_names::mask_loose_names(&code, &mut out);
    loose_names::mask_targets(&code, &mut out);
    out.into_iter().collect()
}

/// What tree-sitter reads in place of the start of `hook useName(`.
const HOOK_AS_FUNCTION: &str = "function ";

/// Overwrites `hook useNa` of each Flow hook declaration with `function `, so tree-sitter reads a
/// function declaration named by the rest of the name; the builder reads `hook` and the whole name
/// from the original text (see `js_function_declaration`). The ANTLR grammar has a
/// `hookDeclaration` alternative that tree-sitter lacks. A name too short to leave a character
/// after `function ` stays a syntax error.
fn hooks_as_functions(chars: &[char], out: &mut [char]) {
    let tokens: Vec<lexer::Raw> = lexer::lex(chars, false)
        .into_iter()
        .filter(|raw| raw.default)
        .collect();
    let text = |raw: &lexer::Raw| chars[raw.start..raw.stop].iter().collect::<String>();
    for (i, hook) in tokens.iter().enumerate() {
        let (Some(name), Some(open)) = (tokens.get(i + 1), tokens.get(i + 2)) else {
            continue;
        };
        let starts_statement = i.checked_sub(1).and_then(|p| tokens.get(p)).is_none_or(|before| {
            before.line < hook.line
                || matches!(
                    before.kind,
                    kind::Kind::SemiColon
                        | kind::Kind::OpenBrace
                        | kind::Kind::CloseBrace
                        | kind::Kind::Export
                        | kind::Kind::Default
                )
        });
        let declaration = text(hook) == "hook"
            && name.kind == kind::Kind::Identifier
            && name.line == hook.line
            && open.kind == kind::Kind::OpenParen;
        if starts_statement && declaration && name.stop > hook.start + HOOK_AS_FUNCTION.len() {
            for (slot, c) in out[hook.start..].iter_mut().zip(HOOK_AS_FUNCTION.chars()) {
                *slot = c;
            }
        }
    }
}

/// Returns the text with each `&` of JSX text or of a JSX attribute string that starts no
/// character reference tree-sitter reads overwritten by an `x` (see `hide_bare_ampersands`).
pub(super) fn repair_jsx_ampersands(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = chars.clone();
    hide_bare_ampersands(&chars, &mut out);
    out.into_iter().collect()
}

/// Overwrites by an `x` each `&` in JSX text or in a JSX attribute string that does not start a
/// reference tree-sitter reads (`&#` and at most five digits, `&#x` and at most six hex digits, or
/// a name, then `;`): tree-sitter fails on `&#128276;` and on an attribute value that ends in `&`,
/// while the ANTLR JSX lexer keeps every `&` in the text or the string. The builder reads JSX text
/// and strings from the original text.
fn hide_bare_ampersands(chars: &[char], out: &mut [char]) {
    for raw in lexer::lex(chars, false) {
        if !matches!(
            raw.kind,
            kind::Kind::JsxText | kind::Kind::JsxStringLiteral
        ) {
            continue;
        }
        for at in raw.start..raw.stop {
            if chars[at] == '&' && !character_reference(&chars[at + 1..raw.stop]) {
                out[at] = 'x';
            }
        }
    }
}

/// Overwrites by an `x` each raw `>` and `}` in JSX text: tree-sitter rejects them, while Babel
/// and the ANTLR JSX lexer (`~[{<]+`) keep them in the text (`<p>a -> b</p>`). Only JavaScript is
/// repaired this way; TSX keeps them as syntax errors, as tsc does. The builder reads JSX text from
/// the original text.
fn hide_raw_closers(chars: &[char], out: &mut [char]) {
    for raw in lexer::lex(chars, false) {
        if raw.kind != kind::Kind::JsxText {
            continue;
        }
        for at in raw.start..raw.stop {
            if matches!(chars[at], '>' | '}') {
                out[at] = 'x';
            }
        }
    }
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
const TYPESCRIPT_MODIFIERS: [&str; 7] = [
    "private",
    "public",
    "protected",
    "readonly",
    "abstract",
    "declare",
    "override",
];

/// Turns the space after each TypeScript modifier that a name follows on the same line into a line
/// break, so tree-sitter-javascript reads two class fields, as the ANTLR grammar does.
fn break_after_modifiers(chars: &[char], out: &mut [char]) {
    let tokens: Vec<lexer::Raw> = lexer::lex(chars, false)
        .into_iter()
        .filter(|raw| raw.default)
        .collect();
    for pair in tokens.windows(2) {
        let word: String = chars[pair[0].start..pair[0].stop].iter().collect();
        let next = chars.get(pair[1].start).copied().unwrap_or(' ');
        let gap = &chars[pair[0].stop..pair[1].start];
        let named = next.is_alphabetic() || next == '_' || next == '$' || next == '#';
        if TYPESCRIPT_MODIFIERS.contains(&word.as_str())
            && named
            && !gap.is_empty()
            && gap.iter().all(|&c| c == ' ' || c == '\t')
        {
            out[pair[0].stop] = '\n';
        }
    }
}
