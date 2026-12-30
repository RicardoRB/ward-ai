//! Classifies every token for spacing. Whether `-`, `*`, `&`, `!` and `?` are prefix or binary
//! follows from the token before, comments left out; the roles settle the rest.

use super::parse::Token;
use super::roles::Role;

/// How a token spaces against its neighbours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A name, literal or other token that can end an operand.
    Operand,
    /// A keyword: it is followed by a space.
    Keyword,
    /// A lifetime or loop label.
    Lifetime,
    /// A binary operator, or any operator with a space on each side.
    Binary,
    /// A prefix operator: it attaches to its operand.
    Prefix,
    /// `?` after an operand.
    Postfix,
    /// `||` that opens a closure without parameters.
    EmptyClosure,
    /// `!` of a macro invocation.
    Bang,
    /// `(` or `[`.
    Open,
    /// `)` or `]`.
    Close,
    LeftBrace,
    RightBrace,
    Comma,
    Semi,
    Colon,
    Dot,
    PathSeparator,
    /// `..`, `..=` or `...`.
    Range,
    Pound,
    Dollar,
    /// A `<` of generic parameters or arguments.
    AngleOpen,
    /// A `<` of a qualified path.
    QualifiedOpen,
    /// A `>` that closes generic brackets.
    AngleClose,
    /// The first `|` of closure parameters.
    PipeOpen,
    /// The second `|` of closure parameters.
    PipeClose,
    /// The `|` between the alternatives of a pattern.
    PatternBar,
    Comment,
}

const OPERAND_WORDS: [&str; 15] = [
    "self", "Self", "super", "crate", "$crate", "true", "false", "await", "_", "macro_rules",
    "union", "auto", "default", "raw", "safe",
];
const PREFIX_CAPABLE: [&str; 4] = ["-", "*", "&", "&&"];
const OPERATORS: [&str; 27] = [
    "=", "==", "!=", "<", ">", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "^=", "&=", "|=", "<<=",
    ">>=", "=>", "->", "+", "/", "%", "^", "|", "@", "&&", "||",
];

/// Classifies the tokens in order: one kind per token.
pub(super) fn of(tokens: &[Token], roles: &[Role]) -> Vec<Kind> {
    let mut kinds: Vec<Kind> = Vec::with_capacity(tokens.len());
    // The last token that is no comment: an operator after `a // why` is as binary as after `a`.
    // None after an attribute, which is no operand either.
    let mut last: Option<usize> = None;
    for (i, token) in tokens.iter().enumerate() {
        let previous = last.map_or(Kind::Comment, |b| kinds[b]);
        let kind = classify(token, last.map(|b| &tokens[b]), previous, roles[i]);
        kinds.push(kind);
        if kind != Kind::Comment {
            last = (roles[i] != Role::AttributeClose).then_some(i);
        }
    }
    kinds
}

/// Whether a token of this kind can end an operand, so that an operator after it is binary.
pub(super) const fn ends_operand(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Operand | Kind::Close | Kind::AngleClose | Kind::Postfix
    )
}

fn classify(token: &Token, before: Option<&Token>, previous: Kind, role: Role) -> Kind {
    if let Some(kind) = by_role(role) {
        return kind;
    }
    if token.is_comment() {
        return Kind::Comment;
    }
    let text = token.text.as_str();
    if let Some(kind) = punctuation(text) {
        return kind;
    }
    if matches!(text, ".." | "..=" | "...") {
        return Kind::Range;
    }
    operator(token, before, previous).unwrap_or_else(|| word(token))
}

const fn by_role(role: Role) -> Option<Kind> {
    match role {
        Role::OpenAttached => Some(Kind::AngleOpen),
        Role::OpenQualified => Some(Kind::QualifiedOpen),
        Role::CloseAngle => Some(Kind::AngleClose),
        Role::ClosureOpen => Some(Kind::PipeOpen),
        Role::ClosureClose => Some(Kind::PipeClose),
        Role::PatternBar => Some(Kind::PatternBar),
        _ => None,
    }
}

fn punctuation(text: &str) -> Option<Kind> {
    Some(match text {
        "(" | "[" => Kind::Open,
        ")" | "]" => Kind::Close,
        "{" => Kind::LeftBrace,
        "}" => Kind::RightBrace,
        "," => Kind::Comma,
        ";" => Kind::Semi,
        ":" => Kind::Colon,
        "." => Kind::Dot,
        "::" => Kind::PathSeparator,
        "#" => Kind::Pound,
        "$" => Kind::Dollar,
        _ => return None,
    })
}

fn operator(token: &Token, before: Option<&Token>, previous: Kind) -> Option<Kind> {
    let text = token.text.as_str();
    let operand = ends_operand(previous);
    if text == "!" {
        return Some(bang(token, before, previous));
    }
    if text == "?" {
        // a block is an operand of `?`: `match x { … }?`
        return Some(if operand || previous == Kind::RightBrace { Kind::Postfix } else { Kind::Prefix });
    }
    if PREFIX_CAPABLE.contains(&text) && !operand {
        return Some(Kind::Prefix);
    }
    if text == "||" && !operand {
        return Some(Kind::EmptyClosure);
    }
    (OPERATORS.contains(&text) || PREFIX_CAPABLE.contains(&text)).then_some(Kind::Binary)
}

fn bang(token: &Token, before: Option<&Token>, previous: Kind) -> Kind {
    match before {
        Some(before) if before.text == "->" => Kind::Operand,
        Some(before) if previous == Kind::Operand && before.end == token.start => Kind::Bang,
        _ => Kind::Prefix,
    }
}

/// A word: `KW_` tokens are keywords, a lifetime is a lifetime, everything else an operand.
fn word(token: &Token) -> Kind {
    let text = token.text.as_str();
    if OPERAND_WORDS.contains(&text) {
        return Kind::Operand;
    }
    if token.kind == "LIFETIME_OR_LABEL" {
        return Kind::Lifetime;
    }
    // A keyword's display name is its quoted text, as `'fn'` or `''static'`.
    let quoted = token.kind.starts_with('\'')
        && token.kind[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '\'');
    if quoted { Kind::Keyword } else { Kind::Operand }
}
