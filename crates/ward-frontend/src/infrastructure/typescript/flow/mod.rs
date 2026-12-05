//! The Flow type stripper of the 0.12.x Java frontend (`dev.ward.analysis.frontend.antlr.flow`):
//! blanks the Flow type syntax of a JavaScript text so the JavaScript parser reads the values.
//! Every removed character becomes a space and line breaks stay, so no offset, line or column of
//! the remaining code moves. Pure string to string; no I/O.

mod blanker;
mod brackets;
mod declares;
mod enums;
mod import_specifiers;
mod keyword_types;
mod kind;
mod lexer;
mod lexer_default;
mod lexer_jsx;
mod lexer_literals;
mod marks;
mod matches;
mod pragma;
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
    break_after_modifiers(&chars, &mut out);
    out.into_iter().collect()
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
