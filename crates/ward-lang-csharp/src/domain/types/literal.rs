//! The type and the value of a literal, by the lexical rules of the C# specification (ECMA-334
//! section 6.4.5): the integer suffixes and the first type that holds the value, the real
//! suffixes, and the escapes of a string.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::ConstantValue;

/// The radix of hexadecimal digits.
const HEX_RADIX: u32 = 16;

/// The digits of a `\u` escape, of a `\U` escape, and the most digits of a `\x` escape.
const UNICODE_SHORT_DIGITS: usize = 4;
const UNICODE_LONG_DIGITS: usize = 8;
const MAX_HEX_ESCAPE_DIGITS: usize = 4;

/// What a literal is: the keyword of its type and its value when one is read.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Literal {
    pub keyword: &'static str,
    pub value: Option<ConstantValue>,
}

/// The literal a `literal` node is. `null` and the raw string forms have no type read.
pub(super) fn of(node: &SyntaxNode) -> Option<Literal> {
    let [only] = node.children.as_slice() else { return None };
    let written = crate::domain::syntax::text(only);
    match only.kind.as_str() {
        "Integer_Literal" => integer(&written),
        "Real_Literal" => real(&written),
        "Character_Literal" => Some(Literal { keyword: "char", value: None }),
        "boolean_literal" => Some(Literal { keyword: "bool", value: Some(ConstantValue::Bool(written == "true")) }),
        kind if kind.contains("String_Literal") => Some(Literal { keyword: "string", value: string(&written).map(ConstantValue::Text) }),
        _ => None,
    }
}

fn integer(written: &str) -> Option<Literal> {
    let clean: String = written.chars().filter(|c| *c != '_').collect();
    let digits_end = clean.trim_end_matches(['u', 'U', 'l', 'L']).len();
    let suffix = clean[digits_end..].to_ascii_lowercase();
    let body = &clean[..digits_end];
    let value = match body.get(..2).map(str::to_ascii_lowercase).as_deref() {
        Some("0x") => u64::from_str_radix(&body[2..], HEX_RADIX),
        Some("0b") => u64::from_str_radix(&body[2..], 2),
        _ => body.parse::<u64>(),
    }
    .ok()?;
    let keyword = match suffix.as_str() {
        "" => first_fit(value, &["int", "uint", "long", "ulong"]),
        "u" => first_fit(value, &["uint", "ulong"]),
        "l" => first_fit(value, &["long", "ulong"]),
        "ul" | "lu" => "ulong",
        _ => return None,
    };
    Some(Literal { keyword, value: i64::try_from(value).ok().map(ConstantValue::Long) })
}

fn first_fit(value: u64, candidates: &[&'static str]) -> &'static str {
    let max = |keyword: &str| match keyword {
        "int" => u64::from(u32::MAX >> 1),
        "uint" => u64::from(u32::MAX),
        "long" => i64::MAX.unsigned_abs(),
        _ => u64::MAX,
    };
    candidates.iter().copied().find(|keyword| value <= max(keyword)).unwrap_or("ulong")
}

fn real(written: &str) -> Option<Literal> {
    let clean: String = written.chars().filter(|c| *c != '_').collect();
    let (body, keyword) = match clean.chars().last()?.to_ascii_lowercase() {
        'f' => (&clean[..clean.len() - 1], "float"),
        'd' => (&clean[..clean.len() - 1], "double"),
        'm' => (&clean[..clean.len() - 1], "decimal"),
        _ => (clean.as_str(), "double"),
    };
    let value = match keyword {
        "decimal" => None,
        "float" => body.parse::<f32>().ok().map(|number| ConstantValue::Double(f64::from(number))),
        _ => body.parse::<f64>().ok().map(ConstantValue::Double),
    };
    Some(Literal { keyword, value })
}

/// The value of a regular or verbatim string literal; none for any other form or an escape not read.
fn string(written: &str) -> Option<String> {
    if let Some(verbatim) = written.strip_prefix("@\"") {
        return Some(verbatim.strip_suffix('"')?.replace("\"\"", "\""));
    }
    if written.starts_with("\"\"\"") {
        return None;
    }
    unescape(written.strip_prefix('"')?.strip_suffix('"')?)
}

fn unescape(body: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(escaped(&mut chars)?);
    }
    Some(out)
}

/// The characters a backslash and one letter stand for.
const SIMPLE_ESCAPES: [(char, char); 10] = [('\\', '\\'), ('"', '"'), ('\'', '\''), ('0', '\0'), ('a', '\u{7}'), ('b', '\u{8}'), ('f', '\u{c}'), ('n', '\n'), ('r', '\r'), ('t', '\t')];

fn escaped(chars: &mut std::str::Chars<'_>) -> Option<char> {
    let letter = chars.next()?;
    if let Some((_, found)) = SIMPLE_ESCAPES.iter().find(|(written, _)| *written == letter) {
        return Some(*found);
    }
    match letter {
        'v' => Some('\u{b}'),
        'u' => hex_char(chars, UNICODE_SHORT_DIGITS, UNICODE_SHORT_DIGITS),
        'U' => hex_char(chars, UNICODE_LONG_DIGITS, UNICODE_LONG_DIGITS),
        'x' => hex_char(chars, 1, MAX_HEX_ESCAPE_DIGITS),
        _ => None,
    }
}

/// A character of `min` to `max` hexadecimal digits.
fn hex_char(chars: &mut std::str::Chars<'_>, min: usize, max: usize) -> Option<char> {
    let mut digits = String::new();
    let mut ahead = chars.clone();
    while digits.len() < max {
        match ahead.next() {
            Some(c) if c.is_ascii_hexdigit() => digits.push(c),
            _ => break,
        }
    }
    if digits.len() < min {
        return None;
    }
    chars.nth(digits.len() - 1);
    char::from_u32(u32::from_str_radix(&digits, HEX_RADIX).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(written: &str) -> Option<(&'static str, Option<ConstantValue>)> {
        integer(written).map(|l| (l.keyword, l.value))
    }

    #[test]
    fn an_integer_takes_the_first_type_that_holds_it_and_its_suffix_narrows_the_list() {
        assert_eq!(int("5"), Some(("int", Some(ConstantValue::Long(5)))));
        assert_eq!(int("2147483648").map(|l| l.0), Some("uint"));
        assert_eq!(int("4294967296").map(|l| l.0), Some("long"));
        assert_eq!(int("9223372036854775808"), Some(("ulong", None)));
        assert_eq!(int("0xFFFF_FFFF").map(|l| l.0), Some("uint"));
        assert_eq!(int("0b101"), Some(("int", Some(ConstantValue::Long(5)))));
        assert_eq!(int("7u").map(|l| l.0), Some("uint"));
        assert_eq!(int("7UL").map(|l| l.0), Some("ulong"));
        assert_eq!(int("7Lu").map(|l| l.0), Some("ulong"));
        assert_eq!(int("5L").map(|l| l.0), Some("long"));
        assert_eq!(int("0x10l").map(|l| l.0), Some("long"));
        assert_eq!(int("99999999999999999999999"), None);
        assert_eq!(int("1ll"), None);
    }

    #[test]
    fn a_real_is_a_double_unless_a_suffix_says_otherwise() {
        let kind = |text: &str| real(text).map(|l| l.keyword);
        assert_eq!(kind("1.5"), Some("double"));
        assert_eq!(kind("1.5d"), Some("double"));
        assert_eq!(kind("1e3"), Some("double"));
        assert_eq!(kind("1.5F"), Some("float"));
        assert_eq!(kind("3m"), Some("decimal"));
        assert_eq!(real("2.5").and_then(|l| l.value), Some(ConstantValue::Double(2.5)));
        assert_eq!(real("3m").and_then(|l| l.value), None);
    }

    #[test]
    fn a_string_value_is_read_for_regular_and_verbatim_forms_and_not_for_the_others() {
        assert_eq!(string(r#""a\tbA\x42""#).as_deref(), Some("a\tbAB"));
        assert_eq!(string(r#"@"a\b""c""#).as_deref(), Some("a\\b\"c"));
        assert_eq!(string("\"\"\"raw\"\"\""), None);
        assert_eq!(string(r#""\\ \" \' \0 \a \b \f \n \r \v \U00000041""#).as_deref(), Some("\\ \" ' \0 \u{7} \u{8} \u{c} \n \r \u{b} A"));
        assert_eq!(string(r#""\q""#), None);
        assert_eq!(string(r#""\u12""#), None);
        assert_eq!(string(r#""\uD800""#), None);
    }
}
