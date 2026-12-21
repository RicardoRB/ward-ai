//! The type and constant value of a literal.
use crate::domain::radix::{HEX_RADIX, OCTAL_RADIX};
use super::jtype::{JType, NULL, STRING};
use super::syntax::text;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::ConstantValue;

/// The hexadecimal digits of a `\u` escape.
const UNICODE_ESCAPE_DIGITS: usize = 4;

/// A literal: its type and, when it has one, its constant value.
pub(super) struct Literal {
    pub ty: JType,
    pub value: Option<ConstantValue>,
}

pub(super) fn of(node: &SyntaxNode) -> Option<Literal> {
    let raw = text(node);
    let kind = leaf_kind(node);
    match kind {
        "DECIMAL_LITERAL" | "HEX_LITERAL" | "OCT_LITERAL" | "BINARY_LITERAL" => Some(integer(kind, &raw)),
        "STRING_LITERAL" => Some(Literal {
            ty: JType::class(STRING),
            value: Some(ConstantValue::Text(unescape(raw.get(1..raw.len().saturating_sub(1))?))),
        }),
        "TEXT_BLOCK" => Some(Literal { ty: JType::class(STRING), value: None }),
        "CHAR_LITERAL" => Some(Literal {
            ty: JType::primitive("char"),
            value: unescape(raw.get(1..raw.len().saturating_sub(1))?).chars().next().map(|c| ConstantValue::Text(c.to_string())),
        }),
        "BOOL_LITERAL" => Some(Literal { ty: JType::primitive("boolean"), value: Some(ConstantValue::Bool(raw == "true")) }),
        "NULL_LITERAL" => Some(Literal { ty: JType::class(NULL), value: None }),
        "FLOAT_LITERAL" | "HEX_FLOAT_LITERAL" => Some(floating(&raw)),
        _ => None,
    }
}

fn leaf_kind(node: &SyntaxNode) -> &str {
    node.children.first().map_or(node.kind.as_str(), leaf_kind)
}

fn integer(kind: &str, raw: &str) -> Literal {
    let cleaned = raw.replace('_', "");
    let long = cleaned.ends_with(['l', 'L']);
    let digits = cleaned.trim_end_matches(['l', 'L']);
    let (radix, digits) = match kind {
        "HEX_LITERAL" => (HEX_RADIX, digits.get(2..).unwrap_or("")),
        "BINARY_LITERAL" => (2, digits.get(2..).unwrap_or("")),
        "OCT_LITERAL" => (OCTAL_RADIX, digits.get(1..).unwrap_or("")),
        _ => (10, digits),
    };
    let parsed = u64::from_str_radix(if digits.is_empty() { "0" } else { digits }, radix).ok();
    // An int literal wraps to 32 bits, as `0xFFFFFFFF` is -1.
    let value = parsed.map(|number| if long { number as i64 } else { i64::from(number as u32 as i32) });
    Literal { ty: JType::primitive(if long { "long" } else { "int" }), value: value.map(ConstantValue::Long) }
}

fn floating(raw: &str) -> Literal {
    let cleaned = raw.replace('_', "");
    let single = cleaned.ends_with(['f', 'F']);
    let number = cleaned.trim_end_matches(['f', 'F', 'd', 'D']).parse::<f64>().ok();
    Literal { ty: JType::primitive(if single { "float" } else { "double" }), value: number.map(ConstantValue::Double) }
}

fn unescape(body: &str) -> String {
    let mut out = String::new();
    let mut chars = body.chars();
    while let Some(next) = chars.next() {
        if next != '\\' {
            out.push(next);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('b') => out.push('\u{8}'),
            Some('f') => out.push('\u{c}'),
            Some('s') => out.push(' '),
            Some('u') => out.push(unicode(&mut chars)),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

fn unicode(chars: &mut std::str::Chars<'_>) -> char {
    let rest: String = chars.clone().skip_while(|c| *c == 'u').collect();
    let digits: String = rest.chars().take(UNICODE_ESCAPE_DIGITS).collect();
    let skipped = chars.clone().take_while(|c| *c == 'u').count();
    match u32::from_str_radix(&digits, HEX_RADIX).ok().and_then(char::from_u32) {
        Some(found) => {
            chars.nth(skipped + UNICODE_ESCAPE_DIGITS - 1);
            found
        }
        None => 'u',
    }
}
