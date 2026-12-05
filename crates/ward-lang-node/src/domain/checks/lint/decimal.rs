//! The canonical text of a decimal number, as Java's
//! `new BigDecimal(text).stripTrailingZeros().toPlainString()` writes it.

/// The largest exponent read; Java's `BigDecimal` refuses a scale beyond an `int`.
const MAX_EXPONENT: i64 = i32::MAX as i64;

/// The most zeros written out; a number scaled further keeps its exponent, so that a literal such
/// as `1e999999999` does not fill the memory with zeros.
const MAX_PLAIN_ZEROS: i64 = 4096;

/// The parts of a decimal literal: its sign, its digits and the power of ten that scales them.
struct Decimal {
    negative: bool,
    digits: String,
    exponent: i64,
}

/// The canonical text of `text` read as a `BigDecimal`, or none when it is not a decimal number.
pub(super) fn canonical_decimal(text: &str) -> Option<String> {
    let decimal = parse(text)?;
    Some(plain(&decimal))
}

fn parse(text: &str) -> Option<Decimal> {
    let (negative, unsigned) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(index) => (&unsigned[..index], exponent_of(&unsigned[index + 1..])?),
        None => (unsigned, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if whole.len() + fraction.len() == 0 || !all_digits(whole) || !all_digits(fraction) {
        return None;
    }
    let fraction_length = i64::try_from(fraction.len()).ok()?;
    Some(Decimal {
        negative,
        digits: format!("{whole}{fraction}"),
        exponent: exponent - fraction_length,
    })
}

fn exponent_of(text: &str) -> Option<i64> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse::<i64>()
        .ok()
        .filter(|value| value.abs() <= MAX_EXPONENT)
}

fn plain(decimal: &Decimal) -> String {
    let significant = decimal.digits.trim_start_matches('0');
    let stripped = significant.trim_end_matches('0');
    if stripped.is_empty() {
        return "0".to_owned();
    }
    let zeros = significant.len() - stripped.len();
    let exponent = decimal.exponent + i64::try_from(zeros).unwrap_or(0);
    let sign = if decimal.negative { "-" } else { "" };
    let length = i64::try_from(stripped.len()).unwrap_or(i64::MAX);
    let body = if exponent.abs() > MAX_PLAIN_ZEROS {
        format!("{stripped}E{exponent}")
    } else if exponent >= 0 {
        format!(
            "{stripped}{}",
            "0".repeat(usize::try_from(exponent).unwrap_or(0))
        )
    } else if -exponent >= length {
        let lead = usize::try_from(-exponent - length).unwrap_or(0);
        format!("0.{}{stripped}", "0".repeat(lead))
    } else {
        let point = usize::try_from(length + exponent).unwrap_or(0);
        format!("{}.{}", &stripped[..point], &stripped[point..])
    };
    format!("{sign}{body}")
}

#[cfg(test)]
mod tests {
    use super::canonical_decimal;

    #[test]
    fn numbers_are_written_without_trailing_zeros() {
        assert_eq!(canonical_decimal("1").as_deref(), Some("1"));
        assert_eq!(canonical_decimal("1.0").as_deref(), Some("1"));
        assert_eq!(canonical_decimal("1.50").as_deref(), Some("1.5"));
        assert_eq!(canonical_decimal("100").as_deref(), Some("100"));
        assert_eq!(canonical_decimal("0.0").as_deref(), Some("0"));
        assert_eq!(canonical_decimal("-0").as_deref(), Some("0"));
        assert_eq!(canonical_decimal(".5").as_deref(), Some("0.5"));
        assert_eq!(canonical_decimal("5.").as_deref(), Some("5"));
        assert_eq!(canonical_decimal("1e3").as_deref(), Some("1000"));
        assert_eq!(canonical_decimal("12E-3").as_deref(), Some("0.012"));
        assert_eq!(canonical_decimal("-0012.340").as_deref(), Some("-12.34"));
        assert_eq!(canonical_decimal("10e9999").as_deref(), Some("1E10000"));
    }

    #[test]
    fn other_texts_are_no_decimal() {
        assert_eq!(canonical_decimal(""), None);
        assert_eq!(canonical_decimal("0x10"), None);
        assert_eq!(canonical_decimal("."), None);
        assert_eq!(canonical_decimal("1e"), None);
        assert_eq!(canonical_decimal("a"), None);
        assert_eq!(canonical_decimal("1.2.3"), None);
    }
}
