//! Magic numbers: numeric literals other than -1, 0, 1 and 2, as Checkstyle's MagicNumber reports
//! them with its default ignored numbers.
use crate::domain::checks::kotlin::source_tokens::{children_of, text_of};
use super::with_value;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::leaves;
use ward_analysis_engine::domain::rule::RuleMatch;

const LITERALS: [&str; 5] = [
    "IntegerLiteral",
    "LongLiteral",
    "HexLiteral",
    "BinLiteral",
    "RealLiteral",
];
const MINUS: &str = "-";
const IGNORED: [i64; 4] = [-1, 0, 1, 2];
const HEX_RADIX: u32 = 16;
const BINARY_RADIX: u32 = 2;
const PREFIX_LENGTH: usize = 2;

/// Each numeric literal other than -1, 0, 1 and 2. Literals of a `const val`, of `hashCode`, a
/// literal receiver (`16.dp`), a named argument value and a parameter default of an annotation
/// class are not reported. A sign is only read
/// from a unary minus that applies to the literal alone, so `-(5)` is reported as `5`.
#[must_use]
pub fn magic_number(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let mut matches = Vec::new();
    visit(root, false, message, &mut matches);
    matches
}

fn is_literal(node: &SyntaxNode) -> bool {
    LITERALS.contains(&node.kind.as_str())
}

fn visit(node: &SyntaxNode, exempt: bool, message: &str, matches: &mut Vec<RuleMatch>) {
    let inside = exempt || is_exempt(node);
    if node.kind == "prefixUnaryExpression" && is_signed_literal(node) {
        let literal = leaves(node)[1];
        let value = format!("{MINUS}{}", text_of(literal));
        report(literal, &value, inside, message, matches);
    } else if node.children.is_empty() {
        if is_literal(node) {
            report(node, text_of(node), inside, message, matches);
        }
    } else {
        let receiver = has_literal_receiver(node);
        let annotation = is_annotation_class(node);
        for (index, child) in node.children.iter().enumerate() {
            let declared = annotation && child.kind == "primaryConstructor";
            visit(child, inside || declared || (receiver && index == 0), message, matches);
        }
    }
}

fn report(literal: &SyntaxNode, text: &str, exempt: bool, message: &str, out: &mut Vec<RuleMatch>) {
    if !exempt && is_magic(text) {
        out.push(RuleMatch::at(literal.span, with_value(message, text)));
    }
}

fn is_exempt(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "valueArgument" => is_named_argument(node),
        "propertyDeclaration" => children_of(node, "modifierList")
            .into_iter()
            .flat_map(leaves)
            .any(|leaf| text_of(leaf) == "const"),
        "functionDeclaration" => leaves(node).iter().any(|leaf| text_of(leaf) == "hashCode"),
        _ => false,
    }
}

/// A default of an annotation class's parameter is named by the parameter.
fn is_annotation_class(node: &SyntaxNode) -> bool {
    node.kind == "classDeclaration"
        && children_of(node, "modifierList")
            .into_iter()
            .flat_map(leaves)
            .any(|leaf| text_of(leaf) == "annotation")
}

fn is_named_argument(argument: &SyntaxNode) -> bool {
    let leaves = leaves(argument);
    leaves.len() > 1 && text_of(leaves[1]) == "="
}

/// Whether the node is a literal followed by a member access, as in `16.dp`.
fn has_literal_receiver(node: &SyntaxNode) -> bool {
    if node.kind != "postfixUnaryExpression" || node.children.len() < 2 {
        return false;
    }
    let all = leaves(node);
    all.len() > 2
        && is_literal(all[0])
        && text_of(all[1]) == "."
        && leaves(&node.children[0]).len() == 1
}

fn is_signed_literal(prefix: &SyntaxNode) -> bool {
    let all = leaves(prefix);
    all.len() == 2 && text_of(all[0]) == MINUS && is_literal(all[1])
}

/// The value of a numeric literal, as far as the magic test needs it.
#[derive(Debug, PartialEq, Eq)]
enum Value {
    /// An integer small enough to compare with the ignored numbers.
    Small(i64),
    /// Any other number.
    Other,
}

/// Whether the literal text is a number other than -1, 0, 1 and 2; an unknown form is not.
fn is_magic(text: &str) -> bool {
    value(text).is_some_and(|v| !matches!(v, Value::Small(n) if IGNORED.contains(&n)))
}

/// The value of a literal with its sign, or `None` when its form is unknown.
fn value(literal: &str) -> Option<Value> {
    if let Some(magnitude) = literal.strip_prefix(MINUS) {
        return value(magnitude).map(|v| match v {
            Value::Small(n) => Value::Small(-n),
            Value::Other => Value::Other,
        });
    }
    let text = literal.replace('_', "");
    let prefix = text.get(..PREFIX_LENGTH).map(str::to_ascii_lowercase);
    match prefix.as_deref() {
        Some("0x") => radix_integer(&text[PREFIX_LENGTH..], HEX_RADIX),
        Some("0b") => radix_integer(&text[PREFIX_LENGTH..], BINARY_RADIX),
        _ => decimal(strip_suffix(&text)),
    }
}

/// The digits of a hexadecimal or binary literal, whose letters are not suffixes.
fn radix_integer(digits: &str, radix: u32) -> Option<Value> {
    let body = digits
        .strip_suffix('L')
        .or_else(|| digits.strip_suffix('l'))
        .unwrap_or(digits);
    let body = body.strip_prefix('+').unwrap_or(body);
    if body.is_empty() || !body.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    let significant = body.trim_start_matches('0');
    Some(
        match i64::from_str_radix(
            if significant.is_empty() {
                "0"
            } else {
                significant
            },
            radix,
        ) {
            Ok(n) => Value::Small(n),
            Err(_) => Value::Other,
        },
    )
}

fn strip_suffix(text: &str) -> &str {
    text.strip_suffix(|c: char| "lLfFdD".contains(c))
        .unwrap_or(text)
}

/// A decimal number in the form `BigDecimal` reads: an optional sign, digits with an optional
/// point, and an optional exponent; its exact value decides whether it is a small integer.
fn decimal(text: &str) -> Option<Value> {
    let (negative, unsigned) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let (mantissa, exponent) = split_exponent(unsigned)?;
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let scale = exponent.checked_sub(i64::try_from(fraction.len()).ok()?)?;
    let value = exact_integer(&digits, scale);
    Some(match value {
        Some(n) if negative => Value::Small(-n),
        Some(n) => Value::Small(n),
        None => Value::Other,
    })
}

/// The mantissa and the exponent of a decimal text, `None` when the exponent is malformed.
fn split_exponent(text: &str) -> Option<(&str, i64)> {
    match text.find(['e', 'E']) {
        Some(at) => {
            let exponent = &text[at + 1..];
            let unsigned = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
            if unsigned.is_empty() || !unsigned.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            Some((&text[..at], exponent.parse().ok()?))
        }
        None => Some((text, 0)),
    }
}

/// The value of `digits × 10^scale` when it is an integer of at most a few digits.
fn exact_integer(digits: &str, scale: i64) -> Option<i64> {
    let significant = digits.trim_start_matches('0');
    if significant.is_empty() {
        return Some(0);
    }
    let trimmed = significant.trim_end_matches('0');
    let zeros = i64::try_from(significant.len() - trimmed.len()).ok()?;
    let exponent = scale.checked_add(zeros)?;
    let length = i64::try_from(trimmed.len()).ok()?;
    if exponent < 0 || length + exponent > SMALL_DIGITS {
        return None;
    }
    let base: i64 = trimmed.parse().ok()?;
    base.checked_mul(10_i64.checked_pow(u32::try_from(exponent).ok()?)?)
}

/// The most digits an integer the magic test compares may have.
const SMALL_DIGITS: i64 = 3;

#[cfg(test)]
mod tests {
    use super::is_magic;

    #[test]
    fn the_ignored_numbers_are_not_magic_in_any_form() {
        for text in [
            "0", "1", "2", "-1", "1.0", "2L", "0x2", "0b1", "1e0", "10e-1", "0.0f", "1_0e-1",
        ] {
            assert!(!is_magic(text), "{text}");
        }
    }

    #[test]
    fn other_numbers_are_magic_and_unknown_forms_are_not() {
        for text in [
            "3",
            "-2",
            "1.5",
            "0xFF",
            "100L",
            "1e10",
            "0x7fffffffffffffffffff",
            "1.0000000001",
        ] {
            assert!(is_magic(text), "{text}");
        }
        for text in ["0x", "abc", "1e", ".", "0bL"] {
            assert!(!is_magic(text), "{text}");
        }
    }
}
