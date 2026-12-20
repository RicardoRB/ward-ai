//! The `hex-format-width-without-zero-flag` check: a `%`-format, `str.format` or f-string field
//! that prints in hexadecimal with a width and no `0` flag right after a literal `\x`, `\u` or `%`.
//!
//! Without the `0` flag the width pads with spaces, so a value below 0x10 gives `\x 9` or `% 9`,
//! which is not the escape the code builds.

use crate::domain::syntax::TRIPLE_QUOTE_LEN;
use super::helpers::{is_token, of_kinds};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, text};

/// The hexadecimal digits that follow each kind of escape: `\x`, `\u` and `\U`.
const HEX_ESCAPE_DIGITS: usize = 2;
const UNICODE_SHORT_DIGITS: usize = 4;
const UNICODE_LONG_DIGITS: usize = 8;

/// A character that stands for an escape sequence whose value does not matter.
const ESCAPED: char = '\u{1}';
const ALIGNMENTS: [char; 4] = ['<', '>', '=', '^'];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Formatting {
    Percent,
    Fields,
}

/// The string literals that format a hexadecimal width without a zero flag after an escape.
#[must_use]
pub fn hex_format_width_without_zero_flag(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom"])
        .into_iter()
        .filter_map(|visit| {
            let literal = Literal::read(visit.node)?;
            let formatting = if literal.interpolated { Formatting::Fields } else { usage(&visit)? };
            let found = match formatting {
                Formatting::Percent => percent_problem(&literal.value),
                Formatting::Fields => field_problem(&literal.value),
            };
            found.then(|| Hit::at(visit.node.span))
        })
        .collect()
}

struct Literal {
    value: String,
    interpolated: bool,
}

impl Literal {
    /// The decoded value of a literal made of string tokens, none of them bytes.
    fn read(atom: &SyntaxNode) -> Option<Self> {
        if atom.children.is_empty() || atom.children.iter().any(|part| part.kind != "STRING") {
            return None;
        }
        let mut literal = Self { value: String::new(), interpolated: false };
        for token in &atom.children {
            literal.push(&text(token))?;
        }
        Some(literal)
    }

    fn push(&mut self, token: &str) -> Option<()> {
        let quote_at = token.find(['"', '\''])?;
        let prefix = token[..quote_at].to_ascii_lowercase();
        if prefix.contains('b') {
            return None;
        }
        let body = strip_quotes(&token[quote_at..])?;
        self.interpolated |= prefix.contains('f');
        if prefix.contains('r') {
            self.value.push_str(body);
        } else {
            self.value.push_str(&unescape(body));
        }
        Some(())
    }
}

fn strip_quotes(quoted: &str) -> Option<&str> {
    let length = if quoted.len() >= 2 * TRIPLE_QUOTE_LEN && (quoted.starts_with("\"\"\"") || quoted.starts_with("'''")) { TRIPLE_QUOTE_LEN } else { 1 };
    quoted.get(length..quoted.len().checked_sub(length)?)
}

fn unescape(body: &str) -> String {
    let mut value = String::new();
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            value.push(c);
            continue;
        }
        match chars.next() {
            Some('\\') => value.push('\\'),
            Some(quote @ ('\'' | '"')) => value.push(quote),
            Some('\n') | None => {}
            Some(escape) => {
                let digits = escape_digits(escape);
                (0..digits).for_each(|_| {
                    chars.next_if(|next| next.is_ascii_hexdigit());
                });
                value.push(ESCAPED);
            }
        }
    }
    value
}

/// How many characters follow the escape letter.
const fn escape_digits(escape: char) -> usize {
    match escape {
        'x' => HEX_ESCAPE_DIGITS,
        'u' => UNICODE_SHORT_DIGITS,
        'U' => UNICODE_LONG_DIGITS,
        _ => 0,
    }
}

/// How the string is used as a format: the left side of `%`, or the receiver of `.format(...)`.
fn usage(visit: &Visit) -> Option<Formatting> {
    let mut child = visit.node;
    for parent in visit.ancestors.iter().rev() {
        let at = parent.children.iter().position(|part| std::ptr::eq(part, child))?;
        if parent.children.len() > 1 {
            return sibling_usage(parent, at);
        }
        child = parent;
    }
    None
}

fn sibling_usage(parent: &SyntaxNode, at: usize) -> Option<Formatting> {
    if at != 0 {
        return None;
    }
    if parent.kind == "atom_expr" {
        return format_call(parent).then_some(Formatting::Fields);
    }
    is_token(&parent.children[1], "%").then_some(Formatting::Percent)
}

fn format_call(atom_expr: &SyntaxNode) -> bool {
    let parts = atom_expr.children.as_slice();
    let attribute = parts.get(1).is_some_and(|trailer| text(trailer) == ".format");
    attribute && parts.get(2).is_some_and(|trailer| text(trailer).starts_with('('))
}

fn escape_before(literal: &str) -> bool {
    literal.ends_with("\\x") || literal.ends_with("\\u") || literal.ends_with('%')
}

// ---- percent format ----

struct PercentSpec {
    length: usize,
    zero: bool,
    width: bool,
    conversion: char,
}

fn percent_problem(value: &str) -> bool {
    let chars: Vec<char> = value.chars().collect();
    let mut literal = String::new();
    let mut at = 0;
    while at < chars.len() {
        if chars[at] != '%' {
            literal.push(chars[at]);
            at += 1;
        } else if chars.get(at + 1) == Some(&'%') {
            literal.push('%');
            at += 2;
        } else if let Some(spec) = percent_spec(&chars[at + 1..]) {
            if spec.padded_hex() && escape_before(&literal) {
                return true;
            }
            literal.clear();
            at += 1 + spec.length;
        } else {
            literal.clear();
            at += 1;
        }
    }
    false
}

impl PercentSpec {
    const fn padded_hex(&self) -> bool {
        self.width && !self.zero && matches!(self.conversion, 'x' | 'X')
    }
}

fn percent_spec(rest: &[char]) -> Option<PercentSpec> {
    let mut at = if rest.first() == Some(&'(') {
        rest.iter().position(|c| *c == ')')? + 1
    } else {
        0
    };
    let mut zero = false;
    while let Some(flag) = rest.get(at).filter(|c| "#0- +".contains(**c)) {
        zero |= *flag == '0';
        at += 1;
    }
    let width = number(rest, &mut at);
    if rest.get(at) == Some(&'.') {
        at += 1;
        number(rest, &mut at);
    }
    if rest.get(at).is_some_and(|c| "hlL".contains(*c)) {
        at += 1;
    }
    let conversion = *rest.get(at)?;
    Some(PercentSpec { length: at + 1, zero, width, conversion })
}

/// Skips digits or one `*`; whether there was one.
fn number(rest: &[char], at: &mut usize) -> bool {
    let start = *at;
    if rest.get(*at) == Some(&'*') {
        *at += 1;
    }
    while rest.get(*at).is_some_and(char::is_ascii_digit) {
        *at += 1;
    }
    *at > start
}

// ---- str.format and f-string fields ----

fn field_problem(value: &str) -> bool {
    let chars: Vec<char> = value.chars().collect();
    let mut literal = String::new();
    let mut at = 0;
    while at < chars.len() {
        let next = chars.get(at + 1);
        match chars[at] {
            '{' if next == Some(&'{') => {
                literal.push('{');
                at += 2;
            }
            '}' if next == Some(&'}') => {
                literal.push('}');
                at += 2;
            }
            '{' => {
                let Some(end) = field_end(&chars, at) else {
                    return false;
                };
                if field_spec(&chars[at + 1..end]).is_some_and(|spec| padded_hex_spec(&spec)) && escape_before(&literal) {
                    return true;
                }
                literal.clear();
                at = end + 1;
            }
            other => {
                literal.push(other);
                at += 1;
            }
        }
    }
    false
}

/// The index of the brace that closes the field opened at `open`.
fn field_end(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (at, c) in chars.iter().enumerate().skip(open) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// The format spec of a field: the text after the first colon outside brackets, with each nested
/// field replaced by a digit.
fn field_spec(field: &[char]) -> Option<String> {
    let mut depth = 0_usize;
    let colon = field.iter().position(|c| {
        match c {
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        *c == ':' && depth == 0
    })?;
    let mut spec = String::new();
    let mut nested = 0_usize;
    for c in &field[colon + 1..] {
        match c {
            '{' => {
                if nested == 0 {
                    spec.push('1');
                }
                nested += 1;
            }
            '}' => nested = nested.saturating_sub(1),
            _ if nested == 0 => spec.push(*c),
            _ => {}
        }
    }
    Some(spec)
}

/// Whether a format spec prints hexadecimal in a width padded with spaces.
fn padded_hex_spec(spec: &str) -> bool {
    let chars: Vec<char> = spec.chars().collect();
    let mut at = 0;
    let mut space_fill = true;
    if chars.len() >= 2 && ALIGNMENTS.contains(&chars[1]) {
        space_fill = chars[0] == ' ';
        at = 2;
    } else if chars.first().is_some_and(|c| ALIGNMENTS.contains(c)) {
        at = 1;
    }
    for optional in ["+- ", "z", "#"] {
        if chars.get(at).is_some_and(|c| optional.contains(*c)) {
            at += 1;
        }
    }
    let zero = chars.get(at) == Some(&'0');
    at += usize::from(zero);
    let width = number(&chars, &mut at);
    if chars.get(at).is_some_and(|c| "_,".contains(*c)) {
        at += 1;
    }
    if chars.get(at) == Some(&'.') {
        at += 1;
        number(&chars, &mut at);
    }
    let rest: String = chars[at..].iter().collect();
    space_fill && !zero && width && (rest == "x" || rest == "X")
}
