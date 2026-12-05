//! Exact comparison of the decimal numbers a schema limit is written as.
use std::cmp::Ordering;

/// A decimal number as sign, digits without leading or trailing zeros, and the position of the
/// decimal point: the value is `0.<digits> * 10^point`.
struct Decimal {
    negative: bool,
    digits: String,
    point: i64,
}

/// Compares two numbers as written (`10`, `-0.5`, `1e3`); none when either is not a number.
#[must_use]
pub fn compare(first: &str, second: &str) -> Option<Ordering> {
    let (left, right) = (parse(first)?, parse(second)?);
    Some(match (left.sign(), right.sign()) {
        (a, b) if a != b => a.cmp(&b),
        (sign, _) => {
            let magnitude = left.magnitude(&right);
            if sign < 0 { magnitude.reverse() } else { magnitude }
        }
    })
}

impl Decimal {
    fn sign(&self) -> i8 {
        match (self.digits.is_empty(), self.negative) {
            (true, _) => 0,
            (false, true) => -1,
            (false, false) => 1,
        }
    }

    fn magnitude(&self, other: &Self) -> Ordering {
        self.point
            .cmp(&other.point)
            .then_with(|| self.digits.cmp(&other.digits))
    }
}

fn parse(text: &str) -> Option<Decimal> {
    let (negative, unsigned) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(at) => (&unsigned[..at], unsigned[at + 1..].parse::<i64>().ok()?),
        None => (unsigned, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if whole.len() + fraction.len() == 0 || !all_digits(whole) || !all_digits(fraction) {
        return None;
    }
    let joined = format!("{whole}{fraction}");
    let trimmed = joined.trim_start_matches('0');
    let leading = joined.len() - trimmed.len();
    let digits = trimmed.trim_end_matches('0').to_owned();
    let point = if digits.is_empty() {
        0
    } else {
        i64::try_from(whole.len()).ok()? - i64::try_from(leading).ok()? + exponent
    };
    Some(Decimal {
        negative,
        digits,
        point,
    })
}

#[cfg(test)]
mod tests {
    use super::compare;
    use std::cmp::Ordering;

    #[test]
    fn compares_as_decimals() {
        assert_eq!(compare("10", "9.5"), Some(Ordering::Greater));
        assert_eq!(compare("1e3", "1000"), Some(Ordering::Equal));
        assert_eq!(compare("-2", "-10"), Some(Ordering::Greater));
        assert_eq!(compare("0.0", "-0"), Some(Ordering::Equal));
        assert_eq!(compare(".5", "0.25"), Some(Ordering::Greater));
        assert_eq!(compare("a", "1"), None);
    }
}
