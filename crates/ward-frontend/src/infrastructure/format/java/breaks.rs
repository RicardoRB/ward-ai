//! The token rules that decide where a Java line breaks and how a bracket scope is kept.

use super::atoms::Atom;
use super::facts::Facts;
use super::frame::Kind;

pub(super) const OPEN_BLOCK: &str = "{";
pub(super) const OPEN_PAREN: &str = "(";
const OPEN_BRACKET: &str = "[";
const CLOSE_BLOCK: &str = "}";
const CLOSE_PAREN: &str = ")";
const CLOSE_BRACKET: &str = "]";
pub(super) const COLON: &str = ":";
const DOT: &str = ".";
const COMMA: &str = ",";
const SEMICOLON: &str = ";";
const AT: &str = "@";
const TYPE_PARAMETERS_OPEN: &str = "<";

/// How tightly the token that starts a continuation line binds, from loosest to tightest.
const PLAIN_LINE: u8 = 0;
const CONDITIONAL_LINE: u8 = 1;
const OPERATOR_LINE: u8 = 2;
const CHAIN_LINE: u8 = 3;

const BINARY: [&str; 20] = [
    "+",
    "-",
    "*",
    "/",
    "%",
    "&&",
    "||",
    "&",
    "|",
    "^",
    "==",
    "!=",
    "<",
    ">",
    "<=",
    ">=",
    "<<",
    ">>",
    ">>>",
    "instanceof",
];

/// The break a token leaves before the next token in the layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Break {
    /// No break was decided.
    Unset,
    /// Nothing between the two tokens.
    None,
    /// One space between the two tokens.
    Space,
    /// A line that prints a space flat and breaks inside a broken group.
    Line,
    /// A line that breaks, one continuation deeper, only when the rest of the list does not fit.
    List,
    /// A line break that always happens.
    Hard,
    /// A continuation line, indented by the continuation levels.
    Continue,
}

/// How tightly the token that starts a continuation line binds.
pub(super) fn line_kind(text: &str) -> u8 {
    if text == DOT {
        CHAIN_LINE
    } else if BINARY.contains(&text) {
        OPERATOR_LINE
    } else if matches!(text, "?" | COLON) {
        CONDITIONAL_LINE
    } else {
        PLAIN_LINE
    }
}

/// Whether a token after a comment can only continue an expression, as a dot or an operator. A
/// `<` is left out: after a comment it opens the type parameters of a member.
pub(super) fn continues_after_comment(previous: &Atom, next: &Atom) -> bool {
    previous.is_comment()
        && !next.is_comment()
        && next.text != TYPE_PARAMETERS_OPEN
        && line_kind(&next.text) > PLAIN_LINE
}

/// Whether a token ends a statement, so a line break after it is not a continuation.
pub(super) fn ends_statement(text: &str) -> bool {
    matches!(text, SEMICOLON | OPEN_BLOCK | CLOSE_BLOCK)
}

/// The break a token asks for before it, from its own text. A dot that starts a line in the
/// source keeps its line, so a call chain stays one call per line.
pub(super) fn before_of(atom: &Atom) -> Break {
    match atom.text.as_str() {
        OPEN_BLOCK => Break::Space,
        DOT if atom.newlines > 0 => Break::Unset,
        DOT | CLOSE_PAREN | CLOSE_BRACKET | COMMA | SEMICOLON => Break::None,
        _ => Break::Unset,
    }
}

/// The break after a closed block, from the token that follows it.
pub(super) fn after_block(text: &str) -> Break {
    match text {
        "else" | "catch" | "finally" | "while" => Break::Space,
        CLOSE_PAREN | CLOSE_BRACKET | COMMA | SEMICOLON | DOT => Break::None,
        _ => Break::Hard,
    }
}

/// The break a token leaves for the token after it.
pub(super) fn after_token(
    index: usize,
    atom: &Atom,
    facts: &Facts,
    block_top: bool,
    group_top: bool,
) -> Break {
    let text = atom.text.as_str();
    if facts.hard_after.contains(&index) {
        Break::Hard
    } else if text == SEMICOLON {
        if block_top { Break::Hard } else { Break::Space }
    } else if text == COMMA && facts.list_commas.contains(&index) {
        Break::List
    } else if text == COMMA {
        if group_top { Break::Line } else { Break::Space }
    } else if text == DOT || text == AT {
        Break::None
    } else {
        Break::Unset
    }
}

/// The scope kind an opening token starts.
pub(super) fn open_kind(index: usize, atom: &Atom, facts: &Facts) -> Kind {
    if atom.text == OPEN_BLOCK {
        if facts.array_opens.contains(&index) { Kind::Group } else { Kind::Block }
    } else if atom.text == OPEN_PAREN && facts.group_opens.contains(&index) {
        Kind::Group
    } else {
        Kind::Raw
    }
}

pub(super) fn closing_of(open: &str) -> &'static str {
    match open {
        OPEN_BLOCK => CLOSE_BLOCK,
        OPEN_PAREN => CLOSE_PAREN,
        _ => CLOSE_BRACKET,
    }
}

pub(super) fn is_open(text: &str) -> bool {
    matches!(text, OPEN_BLOCK | OPEN_PAREN | OPEN_BRACKET)
}

pub(super) fn is_close(text: &str) -> bool {
    matches!(text, CLOSE_BLOCK | CLOSE_PAREN | CLOSE_BRACKET)
}

/// Whether a scope lays its statements out one per line.
pub(super) fn is_block_like(kind: Kind) -> bool {
    matches!(kind, Kind::Block | Kind::Root | Kind::Case)
}

pub(super) fn is_case_label(text: &str) -> bool {
    matches!(text, "case" | "default")
}
