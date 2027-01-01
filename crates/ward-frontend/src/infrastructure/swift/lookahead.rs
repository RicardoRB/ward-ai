//! The token stream the parser reads and the semantic predicates of `SwiftParser.g4`, as
//! `SwiftLookahead`, `SwiftSupport`, `SwiftPatternLookahead`, `SwiftContextualKeywords`,
//! `SwiftGenericArguments` and `SwiftOperatorCharacters` compute them. A position is the index of
//! a token on the default channel; the predicates also read the hidden tokens around it.

use super::lexer::{Channel, Token};

/// The tokens of an enum case pattern: the `.`, the name and the token that ends the pattern.
const ENUM_CASE_TOKENS: usize = 3;

/// Every token, the hidden ones and a final `EOF` included, and the default-channel ones.
pub(crate) struct Stream {
    pub(crate) all: Vec<Token>,
    /// The index in `all` of each default-channel token; the last one is `EOF`.
    pub(crate) on: Vec<usize>,
}

const EOF: &str = "EOF";
/// The token after `nonisolated` and one more modifier.
const AFTER_MODIFIER: usize = 3;

impl Stream {
    pub(crate) fn new(mut all: Vec<Token>, source: &str) -> Self {
        let length = source.chars().count();
        let line = 1 + source.matches('\n').count();
        let column = source.rsplit('\n').next().map_or(0, |last| last.chars().count());
        all.push(Token {
            kind: EOF.into(),
            text: "<EOF>".into(),
            start: length,
            stop: length.wrapping_sub(1),
            line,
            column,
            channel: Channel::Default,
        });
        let on = (0..all.len()).filter(|&i| all[i].channel == Channel::Default).collect();
        Self { all, on }
    }

    /// The index in `all` of the token at position `p`.
    pub(crate) fn index(&self, p: usize) -> usize {
        self.on[p.min(self.on.len() - 1)]
    }

    /// `LT(k)` at position `p`, `k` from 1.
    pub(crate) fn lt(&self, p: usize, k: usize) -> &Token {
        &self.all[self.index(p + k - 1)]
    }

    /// `get(i)` of the whole stream; past the end it is `EOF`.
    fn get(&self, i: usize) -> &Token {
        &self.all[i.min(self.all.len() - 1)]
    }

    fn previous(&self, p: usize) -> Option<&Token> {
        self.index(p).checked_sub(1).map(|i| self.get(i))
    }
}

fn is_kind(token: &Token, kind: &str) -> bool {
    token.kind == kind
}

fn first_is_letter(text: &str) -> bool {
    text.chars().next().is_some_and(char::is_alphabetic)
}

/// A subscript argument label: a name, which may start with `_` (`self[_case: path]`) but is not `_` alone.
fn is_label(text: &str) -> bool {
    first_is_letter(text) || (text.starts_with('_') && text.len() > 1)
}

const MODIFIERS: &[&str] = &[
    "final", "open", "lazy", "weak", "unowned", "dynamic", "optional", "override", "required",
    "convenience", "mutating", "nonmutating", "prefix", "postfix", "infix", "indirect",
];

pub(crate) fn line_break_before(s: &Stream, p: usize) -> bool {
    for i in (0..s.index(p)).rev() {
        let token = s.get(i);
        if token.channel == Channel::Default {
            return false;
        }
        if token.text.contains('\n') {
            return true;
        }
    }
    false
}

fn statement_start(s: &Stream, p: usize) -> bool {
    let previous = (0..s.index(p)).rev().map(|i| s.get(i)).find(|t| t.channel == Channel::Default);
    previous.is_none_or(|previous| {
        line_break_before(s, p) || matches!(previous.text.as_str(), "{" | ";" | ":" | "in")
    })
}

pub(crate) fn expression_statement(s: &Stream, p: usize) -> bool {
    let text = s.lt(p, 1).text.as_str();
    if matches!(text, "if" | "switch") {
        return false;
    }
    !(MODIFIERS.contains(&text) && first_is_letter(&s.lt(p, 2).text))
        && !(text == "nonisolated" && starts_type_declaration(s, p))
}

/// Whether the token after `nonisolated` starts a type declaration, also on a following line: it
/// is then a modifier of that declaration, not an expression.
fn starts_type_declaration(s: &Stream, p: usize) -> bool {
    match s.lt(p, 2).text.as_str() {
        "struct" | "class" | "enum" | "protocol" | "extension" | "typealias" | "func"
        | "public" | "private" | "fileprivate" | "internal" => true,
        "actor" | "final" | "open" | "indirect" | "package" => {
            first_is_letter(&s.lt(p, AFTER_MODIFIER).text)
        }
        _ => false,
    }
}

fn postfix_directive(s: &Stream, p: usize) -> bool {
    if s.lt(p, 1).text != "#if" {
        return false;
    }
    let mut line_ended = false;
    for token in &s.all[s.index(p) + 1..] {
        if token.channel != Channel::Default {
            line_ended = line_ended || token.text.contains('\n');
        } else if line_ended {
            return is_kind(token, "'.'");
        }
    }
    false
}

pub(crate) fn attached(s: &Stream, p: usize) -> bool {
    s.previous(p).is_some_and(|t| t.channel == Channel::Default)
}

fn conditional_mark(s: &Stream, p: usize) -> bool {
    let after = s.index(p) + 1;
    after >= s.all.len() || !operator_character(s.get(after))
}

/// A `.` that no operator character follows: punctuation, not the head of an operator like `...`.
fn lone_dot(s: &Stream, p: usize) -> bool {
    let after = s.index(p) + 1;
    is_kind(s.lt(p, 1), "'.'")
        && (after >= s.all.len()
            || !(is_kind(s.get(after), "'.'") || operator_character(s.get(after))))
}

fn plain_try(s: &Stream, p: usize) -> bool {
    let after = s.index(p) + 1;
    after >= s.all.len() || !matches!(s.get(after).kind.as_str(), "'!'" | "'?'")
}

const HEAD_RANGES: &[(u32, u32)] = &[
    (0x00A1, 0x00A7), (0x00A9, 0x00A9), (0x00AB, 0x00AB), (0x00AC, 0x00AC), (0x00AE, 0x00AE),
    (0x00B0, 0x00B1), (0x00B6, 0x00B6), (0x00BB, 0x00BB), (0x00BF, 0x00BF), (0x00D7, 0x00D7),
    (0x00F7, 0x00F7), (0x2016, 0x2017), (0x2020, 0x2027), (0x2030, 0x203E), (0x2041, 0x2053),
    (0x2055, 0x205E), (0x2190, 0x23FF), (0x2500, 0x2775), (0x2794, 0x2BFF), (0x2E00, 0x2E7F),
    (0x3001, 0x3003), (0x3008, 0x3030),
];

const CHARACTER_RANGES: &[(u32, u32)] = &[
    (0x0300, 0x036F), (0x1DC0, 0x1DFF), (0x20D0, 0x20FF), (0xFE00, 0xFE0F), (0xFE20, 0xFE2F),
];

/// The one character of a token of one BMP character, as `SwiftOperatorCharacters` reads it.
fn single(token: &Token) -> Option<u32> {
    let mut chars = token.text.chars();
    match (token.kind.as_str(), chars.next(), chars.next()) {
        (EOF, _, _) => None,
        (_, Some(c), None) if (c as u32) < 0x1_0000 => Some(c as u32),
        _ => None,
    }
}

fn in_ranges(c: u32, ranges: &[(u32, u32)]) -> bool {
    ranges.iter().any(|&(from, to)| (from..=to).contains(&c))
}

fn head_char(c: u32) -> bool {
    char::from_u32(c).is_some_and(|c| "/=-+!*%<>&|^~?".contains(c)) || in_ranges(c, HEAD_RANGES)
}

fn operator_head(token: &Token) -> bool {
    single(token).is_some_and(head_char)
}

fn operator_character(token: &Token) -> bool {
    single(token).is_some_and(|c| head_char(c) || in_ranges(c, CHARACTER_RANGES))
}

/// The index in `all` of the last token of the operator at `p`.
fn last_operator_token(s: &Stream, p: usize) -> Option<usize> {
    let mut at = s.index(p);
    let dot = |t: &Token| is_kind(t, "'.'");
    if dot(s.get(at)) && (dot(s.get(at + 1)) || operator_character(s.get(at + 1))) {
        at += 2;
        while dot(s.get(at)) || operator_character(s.get(at)) {
            at += 1;
        }
        return Some(at - 1);
    }
    if operator_head(s.get(at)) {
        while operator_character(s.get(at)) && at < s.all.len() - 1 {
            at += 1;
        }
        return Some(at - 1);
    }
    None
}

fn left_space(token: Option<&Token>) -> bool {
    token.is_none_or(|t| {
        matches!(t.kind.as_str(), "WS" | "'('" | "'['" | "'{'" | "','" | "':'" | "';'")
    })
}

fn right_space(token: &Token) -> bool {
    matches!(
        token.kind.as_str(),
        "EOF" | "WS" | "')'" | "']'" | "'}'" | "','" | "':'" | "';'" | "Line_comment" | "Block_comment"
    )
}

/// The token before the operator, the token after it, and where it starts and stops.
fn operator_sides(s: &Stream, p: usize) -> Option<(bool, bool, &Token, usize, usize)> {
    let stop = last_operator_token(s, p)?;
    let start = s.index(p);
    let next = s.get(stop + 1);
    Some((left_space(s.previous(p)), right_space(next), next, start, stop))
}

fn binary_op(s: &Stream, p: usize) -> bool {
    operator_sides(s, p).is_some_and(|(before, after, _, start, stop)| {
        !(stop == start && is_kind(s.get(start), "'?'")) && before == after
    })
}

fn prefix_op(s: &Stream, p: usize) -> bool {
    operator_sides(s, p).is_some_and(|(before, after, ..)| before && !after)
}

fn postfix_op(s: &Stream, p: usize) -> bool {
    operator_sides(s, p).is_some_and(|(before, after, next, start, stop)| {
        let mark = start == stop && matches!(s.get(start).kind.as_str(), "'?'" | "'!'");
        !before
            && (after
                || is_kind(next, "'.'")
                || is_kind(next, "'['")
                || (is_kind(next, "'('") && mark))
    })
}

pub(crate) fn operator(s: &Stream, p: usize, op: &str) -> bool {
    last_operator_token(s, p).is_some_and(|stop| {
        s.all[s.index(p)..=stop].iter().map(|t| t.text.as_str()).collect::<String>() == op
    })
}

fn ends_pattern(s: &Stream, p: usize, ahead: usize, enders: &[&str]) -> bool {
    let text = s.lt(p, ahead).text.as_str();
    if text == "=" {
        return s.lt(p, ahead + 1).text != "=";
    }
    enders.contains(&text)
}

fn expression_pattern(s: &Stream, p: usize) -> bool {
    let first = s.lt(p, 1);
    if is_kind(first, "Identifier") {
        return !ends_pattern(s, p, 2, &[":", ",", ")", "in", "{", "where", "as"]);
    }
    let enum_case = is_kind(first, "'.'") && is_kind(s.lt(p, 2), "Identifier");
    !(enum_case && ends_pattern(s, p, ENUM_CASE_TOKENS, &[":", ",", ")", "{", "where"]))
}

fn labeled_subscript(s: &Stream, p: usize) -> bool {
    if line_break_before(s, p) {
        return false;
    }
    let mut depth = 0_i64;
    let mut ahead = 1;
    while !is_kind(s.lt(p, ahead), EOF) {
        match s.lt(p, ahead).text.as_str() {
            ")" | "]" | "}" => depth -= 1,
            "(" | "[" | "{" => depth += 1,
            _ => {}
        }
        if depth == 0 {
            return false;
        }
        let separator = matches!(s.lt(p, ahead).text.as_str(), "[" | ",");
        if depth == 1
            && separator
            && s.lt(p, ahead + 2).text == ":"
            && is_label(&s.lt(p, ahead + 1).text)
        {
            return true;
        }
        ahead += 1;
    }
    false
}

fn contextual_operator(s: &Stream, p: usize) -> bool {
    let next = s.lt(p, 2);
    matches!(s.lt(p, 1).text.as_str(), "consume" | "each")
        && (is_kind(next, "Identifier") || next.text == "self")
}

/// Whether the `<` at `p` opens generic arguments: `SwiftGenericArguments.opens`.
pub(crate) fn generic_arguments_open(s: &Stream, p: usize) -> bool {
    let open = s.lt(p, 1);
    if !is_kind(open, "'<'") || !attached(s, p) {
        return false;
    }
    let line = open.line;
    let mut depth = 1_i64;
    let mut offset = 2;
    loop {
        let token = s.lt(p, offset);
        if is_kind(token, EOF) || token.line != line {
            return false;
        }
        match token.kind.as_str() {
            "'<'" => depth += 1,
            "'>'" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            let next = s.lt(p, offset + 1);
            return matches!(
                next.kind.as_str(),
                "'('" | "'.'" | "')'" | "']'" | "'}'" | "','" | "';'" | "':'" | "EOF"
            ) || next.line != line;
        }
        if is_kind(token, "'-'") && is_kind(s.lt(p, offset + 1), "'>'") {
            offset += 1;
        } else if depth > 0 && !in_type(s, p, offset) {
            return false;
        }
        offset += 1;
    }
}

fn in_type(s: &Stream, p: usize, offset: usize) -> bool {
    let token = s.lt(p, offset);
    match token.kind.as_str() {
        "'<'" | "'>'" | "'.'" | "','" | "'['" | "']'" | "'('" | "')'" | "':'" | "'?'" | "'!'" => {
            true
        }
        "'&'" => !is_kind(s.lt(p, offset + 1), "'&'"),
        _ => token.text.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '`'),
    }
}

/// A semantic predicate of the grammar.
#[derive(Debug, Clone)]
pub(crate) enum Predicate {
    /// A test of the stream at a position.
    Test(fn(&Stream, usize) -> bool),
    /// The next token has this text.
    Next(String),
    /// The operator at the position is this one.
    Operator(&'static str),
}

impl Predicate {
    /// The predicate with source text `text`, or `None` for one this port does not know.
    pub(crate) fn read(text: &str) -> Option<Self> {
        Some(Self::Test(match text {
            "SwiftLookahead.isStatementStart(_input)" => statement_start,
            "SwiftLookahead.isOnSameLine(_input)" => |s, p| !line_break_before(s, p),
            "SwiftLookahead.isExpressionStatement(_input)" => expression_statement,
            "SwiftLookahead.isPostfixDirective(_input)" => postfix_directive,
            "!SwiftLookahead.isPostfixDirective(_input)" => |s, p| !postfix_directive(s, p),
            "SwiftLookahead.isAttached(_input)" => attached,
            "SwiftLookahead.isConditionalMark(_input)" => conditional_mark,
            "SwiftLookahead.isPlainTry(_input)" => plain_try,
            "!SwiftLookahead.isLoneDot(_input)" => |s, p| !lone_dot(s, p),
            "SwiftPatternLookahead.isExpressionPattern(_input)" => expression_pattern,
            "SwiftPatternLookahead.isLabeledSubscript(_input)" => labeled_subscript,
            "SwiftContextualKeywords.isContextualTypeKeyword(_input)" => contextual_type_keyword,
            "SwiftContextualKeywords.isContextualOperator(_input)" => contextual_operator,
            "SwiftSupport.isBinaryOp(_input)" => binary_op,
            "SwiftSupport.isPrefixOp(_input)" => prefix_op,
            "SwiftSupport.isPostfixOp(_input)" => postfix_op,
            "_input.get(_input.index()-1).getType()!=WS" => {
                |s, p| s.previous(p).is_none_or(|t| !is_kind(t, "WS"))
            }
            _ => return Self::with_text(text),
        }))
    }

    /// A predicate that names the text it wants.
    fn with_text(text: &str) -> Option<Self> {
        Some(match text {
            "SwiftSupport.isOperator(_input,\"&&\")" => Self::Operator("&&"),
            "SwiftSupport.isOperator(_input,\"||\")" => Self::Operator("||"),
            "SwiftSupport.isOperator(_input,\"->\")" => Self::Operator("->"),
            "SwiftSupport.isOperator(_input,\"...\")" => Self::Operator("..."),
            "SwiftSupport.isOperator(_input,\"==\")" => Self::Operator("=="),
            _ => Self::Next(
                text.strip_prefix("_input.LT(1).getText().equals(\"")?.strip_suffix("\")")?.to_owned(),
            ),
        })
    }

    /// Whether it holds at position `p`.
    pub(crate) fn holds(&self, s: &Stream, p: usize) -> bool {
        match self {
            Self::Test(test) => test(s, p),
            Self::Next(word) => s.lt(p, 1).text == *word,
            Self::Operator(op) => operator(s, p, op),
        }
    }
}

fn contextual_type_keyword(s: &Stream, p: usize) -> bool {
    matches!(
        s.lt(p, 1).text.as_str(),
        "any" | "some" | "borrowing" | "consuming" | "sending" | "each" | "isolated"
    )
}
