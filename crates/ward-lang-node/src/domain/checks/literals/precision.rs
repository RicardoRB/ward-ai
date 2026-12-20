//! The check of numeric literals whose digits are not those of the number they are read as.

use super::number::Natural;
use super::{all_leaves, leaf_text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// A power of two below one is a power of five over a power of ten: 2^-n = 5^n / 10^n.
const FIVE_FACTOR: u64 = 5;

/// The bits that one digit of a binary, octal or hexadecimal literal holds.
const BINARY_BITS_PER_DIGIT: u32 = 1;
const OCTAL_BITS_PER_DIGIT: u32 = 3;
const HEX_BITS_PER_DIGIT: u32 = 4;

/// The kinds of the numeric literal tokens.
pub(super) const NUMBERS: [&str; 5] = [
    "DecimalLiteral",
    "HexIntegerLiteral",
    "OctalIntegerLiteral",
    "OctalIntegerLiteral2",
    "BinaryIntegerLiteral",
];
const PREFIX_LETTERS: &str = "xXbBoO";
const MAX_PRECISION: usize = 100;
const PREFIX_LENGTH: usize = 2;
const MANTISSA_BITS: u32 = 52;
const SIGNIFICANT_BITS: usize = 53;
const MAX_BITS: usize = 1024;
const EXPONENT_BIAS: i64 = 1075;
const SUBNORMAL_EXPONENT: i64 = -1074;
const HIDDEN_BIT: u64 = 1 << MANTISSA_BITS;
const EXPONENT_MASK: u64 = 0x7ff;

/// Reports a numeric literal whose digits are not the digits of the number it is read as, like
/// ESLint `no-loss-of-precision`. A base-ten literal is compared with its value rounded to the
/// same number of significant digits; a binary, octal or hexadecimal literal is compared with the
/// digits of its value in that base.
#[derive(Debug, Clone)]
pub struct LossOfPrecisionCheck {
    message: String,
}

impl LossOfPrecisionCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for LossOfPrecisionCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        all_leaves(root)
            .into_iter()
            .filter(|leaf| NUMBERS.contains(&leaf.kind.as_str()) && loses(&leaf_text(leaf)))
            .map(|leaf| RuleMatch::at(leaf.span, self.message.clone()))
            .collect()
    }
}

/// A number as its significant digits and the order of magnitude of the first digit.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Scientific {
    coefficient: String,
    magnitude: i64,
}

fn length(text: &str) -> i64 {
    i64::try_from(text.chars().count()).unwrap_or(i64::MAX)
}

/// The text without its leading zeros, or the text itself when it is only zeros.
fn remove_leading_zeros(text: &str) -> &str {
    let trimmed = text.trim_start_matches('0');
    if trimmed.is_empty() { text } else { trimmed }
}

/// The text without its trailing zeros, or the text itself when it is only zeros.
fn remove_trailing_zeros(text: &str) -> &str {
    let trimmed = text.trim_end_matches('0');
    if trimmed.is_empty() { text } else { trimmed }
}

impl Scientific {
    /// The normalization of an integer, whose trailing zeros are not significant.
    fn of_integer(text: &str) -> Self {
        let trimmed = remove_leading_zeros(text);
        Self {
            coefficient: remove_trailing_zeros(trimmed).to_owned(),
            magnitude: length(trimmed) - 1,
        }
    }

    /// The normalization of a decimal, whose zeros are kept as written.
    fn of_float(text: &str) -> Self {
        let trimmed = remove_leading_zeros(text);
        match trimmed.find('.') {
            Some(0) => {
                let significant = remove_leading_zeros(&trimmed[1..]);
                Self {
                    coefficient: significant.to_owned(),
                    magnitude: length(significant) - length(trimmed),
                }
            }
            Some(point) => Self {
                coefficient: trimmed.replace('.', ""),
                magnitude: length(&trimmed[..point]) - 1,
            },
            None => Self {
                coefficient: trimmed.to_owned(),
                magnitude: length(trimmed) - 1,
            },
        }
    }
}

fn loses(raw: &str) -> bool {
    let digits = raw.replace('_', "");
    if is_base_ten(raw) {
        base_ten_loses(&digits)
    } else {
        other_base_loses(&digits)
    }
}

fn is_base_ten(raw: &str) -> bool {
    !is_prefixed(raw) && !is_legacy_octal(raw)
}

fn is_legacy_octal(raw: &str) -> bool {
    raw.len() > 1 && raw.starts_with('0') && raw[1..].chars().all(|c| ('0'..='7').contains(&c))
}

fn is_prefixed(raw: &str) -> bool {
    let mut chars = raw.chars();
    chars.next() == Some('0') && chars.next().is_some_and(|c| PREFIX_LETTERS.contains(c))
}

fn base_ten_loses(raw: &str) -> bool {
    let Ok(value) = raw.parse::<f64>() else {
        return false;
    };
    if value == 0.0 {
        return false;
    }
    if value.is_infinite() {
        return true;
    }
    let Some(requested) = requested(&raw.to_lowercase()) else {
        return false;
    };
    let precision = requested.coefficient.chars().count();
    precision > MAX_PRECISION || requested != stored(value, precision)
}

fn requested(lower: &str) -> Option<Scientific> {
    let exponent_at = lower.find('e');
    let mantissa = exponent_at.map_or(lower, |at| &lower[..at]);
    let base = if mantissa.contains('.') {
        Scientific::of_float(mantissa)
    } else {
        Scientific::of_integer(mantissa)
    };
    let Some(at) = exponent_at else {
        return Some(base);
    };
    let shift: i64 = lower[at + 1..].parse().ok()?;
    Some(Scientific {
        coefficient: base.coefficient,
        magnitude: base.magnitude + shift,
    })
}

/// The value rounded half up to `precision` significant digits, as JavaScript `toPrecision`
/// does.
fn stored(value: f64, precision: usize) -> Scientific {
    let (digits, scale) = exact(value);
    let mut magnitude = length(&digits) - 1 - scale;
    let mut kept: Vec<u8> = digits.bytes().take(precision).collect();
    if digits.len() > precision && digits.as_bytes()[precision] >= b'5' && round_up(&mut kept) {
        magnitude += 1;
        kept.truncate(precision);
    }
    kept.resize(precision, b'0');
    Scientific {
        coefficient: String::from_utf8(kept).unwrap_or_default(),
        magnitude,
    }
}

/// Adds one to the last of the decimal digits; whether a new first digit was needed.
fn round_up(digits: &mut Vec<u8>) -> bool {
    for digit in digits.iter_mut().rev() {
        if *digit == b'9' {
            *digit = b'0';
        } else {
            *digit += 1;
            return false;
        }
    }
    digits.insert(0, b'1');
    true
}

/// The exact decimal value of a finite double: its digits and their scale.
fn exact(value: f64) -> (String, i64) {
    let bits = value.to_bits();
    let biased = (bits >> MANTISSA_BITS) & EXPONENT_MASK;
    let fraction = bits & (HIDDEN_BIT - 1);
    let significand = if biased == 0 {
        fraction
    } else {
        fraction | HIDDEN_BIT
    };
    let exponent = if biased == 0 {
        SUBNORMAL_EXPONENT
    } else {
        i64::try_from(biased).unwrap_or(0) - EXPONENT_BIAS
    };
    let mut natural = Natural::of(significand);
    let power = u32::try_from(exponent.unsigned_abs()).unwrap_or(0);
    if exponent >= 0 {
        natural.multiply_power(2, power);
        return (natural.decimal(), 0);
    }
    natural.multiply_power(FIVE_FACTOR, power);
    (natural.decimal(), i64::from(power))
}

/// Whether a binary, octal or hexadecimal literal is not the digits of its double value.
fn other_base_loses(raw: &str) -> bool {
    let upper = raw.to_uppercase();
    let bits_per_digit = if upper.starts_with("0B") {
        BINARY_BITS_PER_DIGIT
    } else if upper.starts_with("0X") {
        HEX_BITS_PER_DIGIT
    } else {
        OCTAL_BITS_PER_DIGIT
    };
    let digits = if is_prefixed(raw) {
        &upper[PREFIX_LENGTH..]
    } else {
        &upper[..]
    };
    let Some(bits) = binary(digits, bits_per_digit) else {
        return false;
    };
    let Some(rounded) = round_to_double(&bits) else {
        return true;
    };
    !upper.ends_with(&written(&rounded, bits_per_digit))
}

/// The bits of the digits, most significant first, without leading zeros.
fn binary(digits: &str, bits_per_digit: u32) -> Option<Vec<bool>> {
    if digits.is_empty() {
        return None;
    }
    let radix = 1 << bits_per_digit;
    let mut bits = Vec::new();
    for digit in digits.chars() {
        let value = digit.to_digit(radix)?;
        bits.extend(
            (0..bits_per_digit)
                .rev()
                .map(|shift| value >> shift & 1 == 1),
        );
    }
    let first = bits.iter().position(|bit| *bit).unwrap_or(bits.len());
    Some(bits.split_off(first))
}

/// The integer rounded half to even to the 53 significant bits of a double, or `None` when it is
/// too large for one.
fn round_to_double(bits: &[bool]) -> Option<Vec<bool>> {
    let mut kept = bits.to_vec();
    if bits.len() > SIGNIFICANT_BITS {
        let dropped = &bits[SIGNIFICANT_BITS..];
        let half = dropped[0];
        let above_half = dropped[1..].iter().any(|bit| *bit);
        let odd = bits[SIGNIFICANT_BITS - 1];
        kept[SIGNIFICANT_BITS..].fill(false);
        if half && (above_half || odd) {
            add_at(&mut kept, SIGNIFICANT_BITS - 1);
        }
    }
    (kept.len() <= MAX_BITS).then_some(kept)
}

/// Adds one at the bit `index` of the most-significant-first bits.
fn add_at(bits: &mut Vec<bool>, index: usize) {
    for at in (0..=index).rev() {
        bits[at] = !bits[at];
        if bits[at] {
            return;
        }
    }
    bits.insert(0, true);
}

/// The digits of the integer in the radix of `bits_per_digit`, uppercase, without leading zeros.
fn written(bits: &[bool], bits_per_digit: u32) -> String {
    let width = usize::try_from(bits_per_digit).unwrap_or(1);
    if bits.is_empty() {
        return "0".to_owned();
    }
    let padding = (width - bits.len() % width) % width;
    let mut padded = vec![false; padding];
    padded.extend_from_slice(bits);
    padded
        .chunks(width)
        .map(|chunk| {
            chunk
                .iter()
                .fold(0, |value, bit| value << 1 | u32::from(*bit))
        })
        .filter_map(|value| char::from_digit(value, 1 << bits_per_digit))
        .collect::<String>()
        .to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_ten_literals_compare_with_their_rounded_value() {
        assert!(!loses("1.5"));
        assert!(!loses("0.1"));
        assert!(!loses("1000"));
        assert!(!loses("12_345"));
        assert!(loses("9007199254740993"));
        assert!(loses("5123000000000000000000000000001"));
        assert!(loses("1.0000000000000000001"));
        assert!(loses("1e400"));
        assert!(!loses("0"));
    }

    #[test]
    fn other_bases_compare_with_their_digits() {
        assert!(!loses("0x1F"));
        assert!(!loses("0b1010"));
        assert!(!loses("0o777"));
        assert!(!loses("0777"));
        assert!(loses("0x20000000000001"));
        assert!(!loses("0x20000000000002"));
    }
}
