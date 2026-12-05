//! Exact numbers for the number checks: unsigned integers of any size, written in decimal, and
//! decimal values compared by their value.

const LIMB: u64 = 1_000_000_000;
const LIMB_DIGITS: usize = 9;
const MAX_FACTOR: u64 = 1 << 31;

/// An unsigned integer of any size, as base 10^9 limbs, the lowest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Natural {
    limbs: Vec<u64>,
}

impl Natural {
    /// The integer `value`.
    pub(super) fn of(value: u64) -> Self {
        let mut natural = Self { limbs: Vec::new() };
        natural.add(value);
        natural
    }

    /// Multiplies the integer by `factor`, which must stay below 2^31.
    fn multiply_small(&mut self, factor: u64) {
        let mut carry = 0;
        for limb in &mut self.limbs {
            let product = *limb * factor + carry;
            *limb = product % LIMB;
            carry = product / LIMB;
        }
        while carry > 0 {
            self.limbs.push(carry % LIMB);
            carry /= LIMB;
        }
    }

    /// Adds `value` to the integer.
    fn add(&mut self, value: u64) {
        let mut carry = value;
        let mut index = 0;
        while carry > 0 {
            if index == self.limbs.len() {
                self.limbs.push(0);
            }
            let sum = self.limbs[index] + carry;
            self.limbs[index] = sum % LIMB;
            carry = sum / LIMB;
            index += 1;
        }
    }

    /// Multiplies the integer by `base` raised to `power`.
    pub(super) fn multiply_power(&mut self, base: u64, power: u32) {
        let mut chunk = 1;
        for _ in 0..power {
            if chunk * base >= MAX_FACTOR {
                self.multiply_small(chunk);
                chunk = 1;
            }
            chunk *= base;
        }
        self.multiply_small(chunk);
    }

    /// The integer that the digits in `radix` are, or `None` when a digit is not one of the radix
    /// or there is none.
    pub(super) fn parse(digits: &str, radix: u32) -> Option<Self> {
        if digits.is_empty() {
            return None;
        }
        let mut natural = Self::of(0);
        for digit in digits.chars() {
            natural.multiply_small(u64::from(radix));
            natural.add(u64::from(digit.to_digit(radix)?));
        }
        Some(natural)
    }

    /// The decimal digits, without leading zeros; `0` for zero.
    pub(super) fn decimal(&self) -> String {
        let Some((top, rest)) = self.limbs.split_last() else {
            return "0".to_owned();
        };
        let mut out = top.to_string();
        for limb in rest.iter().rev() {
            out.push_str(&format!("{limb:0LIMB_DIGITS$}"));
        }
        out
    }
}

/// A decimal value: a sign, significant digits without leading or trailing zeros, and the power
/// of ten of the last digit. Zero has no digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Decimal {
    negative: bool,
    digits: String,
    exponent: i64,
}

impl Decimal {
    /// The value of `digits` times ten to `exponent`.
    fn normalized(negative: bool, digits: &str, exponent: i64) -> Self {
        let leading = digits.trim_start_matches('0');
        let significant = leading.trim_end_matches('0');
        if significant.is_empty() {
            return Self {
                negative: false,
                digits: String::new(),
                exponent: 0,
            };
        }
        let trailing = i64::try_from(leading.len() - significant.len()).unwrap_or(i64::MAX);
        Self {
            negative,
            digits: significant.to_owned(),
            exponent: exponent.saturating_add(trailing),
        }
    }

    /// The value of an integer.
    pub(super) fn of_natural(natural: &Natural) -> Self {
        Self::normalized(false, &natural.decimal(), 0)
    }

    /// The value of a small integer.
    pub(super) fn of_integer(value: u64) -> Self {
        Self::of_natural(&Natural::of(value))
    }

    /// The value of a decimal number as Java's `BigDecimal` reads it: an optional sign, digits
    /// with an optional point, and an optional exponent; `None` when it is not one.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let (negative, unsigned) = split_sign(text);
        let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
            Some(at) => (&unsigned[..at], parse_exponent(&unsigned[at + 1..])?),
            None => (unsigned, 0),
        };
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let digits = format!("{whole}{fraction}");
        if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let scale = i64::try_from(fraction.len()).ok()?;
        Some(Self::normalized(negative, &digits, exponent - scale))
    }

    /// The value with the opposite sign.
    pub(super) fn negate(&self) -> Self {
        Self {
            negative: !self.negative && !self.digits.is_empty(),
            ..self.clone()
        }
    }

    /// The value without its sign.
    pub(super) fn abs(&self) -> Self {
        Self {
            negative: false,
            ..self.clone()
        }
    }

    /// Whether the value is an integer from zero to `max`.
    pub(super) fn is_index_up_to(&self, max: u64) -> bool {
        if self.negative || self.exponent < 0 {
            return false;
        }
        let Ok(zeros) = usize::try_from(self.exponent) else {
            return false;
        };
        let limit = max.to_string();
        let length = self.digits.len() + zeros;
        if self.digits.is_empty() || length < limit.len() {
            return true;
        }
        length == limit.len() && format!("{}{}", self.digits, "0".repeat(zeros)) <= limit
    }
}

fn split_sign(text: &str) -> (bool, &str) {
    if let Some(rest) = text.strip_prefix('-') {
        (true, rest)
    } else {
        (false, text.strip_prefix('+').unwrap_or(text))
    }
}

fn parse_exponent(text: &str) -> Option<i64> {
    let (negative, digits) = split_sign(text);
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let value: i64 = digits.parse().ok()?;
    Some(if negative { -value } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn naturals_are_written_in_decimal() {
        let mut natural = Natural::of(1);
        natural.multiply_power(2, 64);
        assert_eq!(natural.decimal(), "18446744073709551616");
        assert_eq!(
            Natural::parse("ff", 16).map(|n| n.decimal()),
            Some("255".to_owned())
        );
        assert_eq!(Natural::parse("8", 8), None);
        assert_eq!(Natural::of(0).decimal(), "0");
    }

    #[test]
    fn decimals_compare_by_value() {
        assert_eq!(Decimal::parse("1.50"), Decimal::parse("15e-1"));
        assert_eq!(Decimal::parse("0.0"), Some(Decimal::of_integer(0)));
        assert_eq!(
            Decimal::parse("-0").map(|d| d.negate()),
            Some(Decimal::of_integer(0))
        );
        assert_eq!(Decimal::parse("5."), Some(Decimal::of_integer(5)));
        assert_eq!(Decimal::parse("x"), None);
        assert_eq!(Decimal::parse("1e"), None);
        assert!(Decimal::parse("4294967294").is_some_and(|d| d.is_index_up_to(4_294_967_294)));
        assert!(!Decimal::parse("4294967295").is_some_and(|d| d.is_index_up_to(4_294_967_294)));
        assert!(!Decimal::parse("1.5").is_some_and(|d| d.is_index_up_to(9)));
        assert!(Decimal::parse("-2").is_some_and(|d| d.abs() == Decimal::of_integer(2)));
    }
}
