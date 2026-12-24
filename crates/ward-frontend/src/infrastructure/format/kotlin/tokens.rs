//! Classifies Kotlin tokens by their ANTLR display names and reads the source gaps between them,
//! as `KotlinTokens` does.

use crate::infrastructure::kotlin::format_parse::Item;

const OPENERS: [&str; 5] = [
    "'('",
    "'['",
    "'{'",
    "LineStrExprStart",
    "MultiLineStrExprStart",
];
const CLOSERS: [&str; 3] = ["RPAREN", "RSQUARE", "'}'"];
const STRING_PARTS: [&str; 13] = [
    "QUOTE_OPEN",
    "'\"'",
    "TRIPLE_QUOTE_OPEN",
    "TRIPLE_QUOTE_CLOSE",
    "MultiLineStringQuote",
    "LineStrRef",
    "LineStrText",
    "LineStrEscapedChar",
    "LineStrExprStart",
    "MultiLineStrRef",
    "MultiLineStrText",
    "MultiLineStrEscapedChar",
    "MultiLineStrExprStart",
];
const DELIMITERS: [&str; 4] = [
    "QUOTE_OPEN",
    "'\"'",
    "TRIPLE_QUOTE_OPEN",
    "TRIPLE_QUOTE_CLOSE",
];
const OPERAND_ENDS: [&str; 15] = [
    "Identifier",
    "IntegerLiteral",
    "RealLiteral",
    "LongLiteral",
    "HexLiteral",
    "BinLiteral",
    "CharacterLiteral",
    "BooleanLiteral",
    "'null'",
    "'this'",
    "RPAREN",
    "RSQUARE",
    "'}'",
    "'\"'",
    "TRIPLE_QUOTE_CLOSE",
];
const NO_SPACE_BEFORE: [&str; 7] = ["','", "RPAREN", "RSQUARE", "'.'", "'::'", "':'", "';'"];
const NO_SPACE_AFTER: [&str; 4] = ["'('", "'['", "'.'", "'::'"];
const SPACE_AFTER: [&str; 2] = ["','", "':'"];
const UNARY_PREFIX: [&str; 5] = ["'+'", "'-'", "'!'", "'++'", "'--'"];
const BINARY: [&str; 20] = [
    "'*'", "'/'", "'%'", "'+'", "'-'", "'&&'", "'&'", "'||'", "'='", "'+='", "'-='", "'*='", "'/='",
    "'%='", "'?:'", "'->'", "'!='", "'=='", "'<='", "'>='",
];
const USE_SITE_TARGETS: [&str; 9] = [
    "'@field'",
    "'@file'",
    "'@property'",
    "'@get'",
    "'@set'",
    "'@receiver'",
    "'@param'",
    "'@setparam'",
    "'@delegate'",
];
const KEYWORDS_BEFORE_PAREN: [&str; 5] = ["'if'", "'for'", "'while'", "'when'", "'catch'"];

/// Whether the source space between two tokens becomes a space, none, or stays as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Spacing {
    Space,
    None,
    Keep,
}

/// The space between two tokens on one line, from their types. A rule is a token pair, so a rewrite
/// never changes a token: only the space between tokens.
pub(super) fn spacing(before: Option<&Item>, prev: &Item, next: &Item) -> Spacing {
    if no_space_before(before, prev, next) || no_space_after(prev, next) {
        return Spacing::None;
    }
    if space_required(prev, next) {
        return Spacing::Space;
    }
    if is_unary_prefix(before, prev) {
        return Spacing::None;
    }
    if BINARY.contains(&prev.name) || BINARY.contains(&next.name) {
        Spacing::Space
    } else {
        Spacing::Keep
    }
}

fn no_space_before(before: Option<&Item>, prev: &Item, next: &Item) -> bool {
    let postfix_bang =
        next.name == "'!'" && (OPERAND_ENDS.contains(&prev.name) || prev.name == "'!'");
    let use_site_colon =
        prev.name == "':'" && before.is_some_and(|b| USE_SITE_TARGETS.contains(&b.name));
    NO_SPACE_BEFORE.contains(&next.name) || postfix_bang || use_site_colon
}

fn no_space_after(prev: &Item, next: &Item) -> bool {
    let call_paren = next.name == "'('" && OPERAND_ENDS.contains(&prev.name);
    NO_SPACE_AFTER.contains(&prev.name) || call_paren
}

fn space_required(prev: &Item, next: &Item) -> bool {
    let keyword_paren = next.name == "'('" && KEYWORDS_BEFORE_PAREN.contains(&prev.name);
    SPACE_AFTER.contains(&prev.name) || next.name == "'{'" || keyword_paren
}

fn is_unary_prefix(before: Option<&Item>, prev: &Item) -> bool {
    UNARY_PREFIX.contains(&prev.name) && !before.is_some_and(|b| OPERAND_ENDS.contains(&b.name))
}

/// Whether a comment runs to the end of its line, so that a line must follow it.
pub(super) fn is_line_comment(item: &Item, text: &str) -> bool {
    item.comment && (text.starts_with("//") || text.starts_with("#!"))
}

/// Whether a token opens a bracket or a string template expression.
pub(super) fn is_opener(item: &Item) -> bool {
    !item.comment && OPENERS.contains(&item.name)
}

/// Whether a token closes a bracket.
pub(super) fn is_closer(item: &Item) -> bool {
    !item.comment && CLOSERS.contains(&item.name)
}

/// Whether a token is a comma.
pub(super) fn is_comma(item: &Item) -> bool {
    item.name == "','"
}

/// Whether the gap lies inside a string literal, where the source's own whitespace is part of the
/// value. A gap at a string's delimiter that faces code is outside the literal.
pub(super) fn is_verbatim(prev: &Item, next: &Item) -> bool {
    let prev_string = STRING_PARTS.contains(&prev.name);
    let next_string = STRING_PARTS.contains(&next.name);
    if !prev_string && !next_string {
        return false;
    }
    if DELIMITERS.contains(&prev.name) && !next_string {
        return false;
    }
    !(DELIMITERS.contains(&next.name) && !prev_string)
}

/// The whitespace between two tokens, empty when they touch.
pub(super) fn gap(chars: &[char], prev: &Item, next: &Item) -> String {
    if next.start <= prev.end {
        return String::new();
    }
    chars[prev.end..next.start].iter().collect()
}
