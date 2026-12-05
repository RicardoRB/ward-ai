//! Shannon entropy of a secret, in bits per byte, as the Java rule computes it.

use std::collections::HashMap;

pub fn of(text: &str) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let mut counts: HashMap<char, u32> = HashMap::new();
    for point in text.chars() {
        *counts.entry(point).or_insert(0) += 1;
    }
    let inverse = 1.0 / text.len() as f64;
    counts.values().map(|count| f64::from(*count) * inverse).map(|frequency| -frequency * frequency.ln() / std::f64::consts::LN_2).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entropy_is_zero_for_one_symbol_and_one_bit_for_two_equal_ones() {
        assert_eq!(of(""), 0.0);
        assert_eq!(of("aaaa"), 0.0);
        assert!((of("abab") - 1.0).abs() < 1e-12);
    }
}
