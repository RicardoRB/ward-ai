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
/// runs it, reads `let` as `StrictLet` and `static` as `Static`: the words that only strict code
/// makes keywords, after a `'use strict'` directive.
pub(super) fn strict_words(text: &str) -> HashSet<usize> {
    let chars: Vec<char> = text.chars().collect();
    let bytes: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
    lexer::lex(&chars, false)
        .iter()
        .filter(|raw| matches!(raw.kind, kind::Kind::StrictLet | kind::Kind::Static))
        .filter_map(|raw| bytes.get(raw.start).copied())
        .collect()
}

/// Returns the text with every JSX attribute or tag name that is a JavaScript keyword (`for`,
/// `default`) overwritten by as many `x` characters: tree-sitter-javascript lexes such a name as
/// the keyword and fails, while the ANTLR JSX lexer reads it as a `JsxIdentifier`. Every byte
/// offset stays, so the tree of the result is shaped over the original text.
pub(super) fn mask_jsx_keywords(text: &str) -> String {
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
    out.into_iter().collect()
}
