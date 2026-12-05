//! How JSON Schema compares and measures the values of a document.
use crate::domain::document::{DocNode, Kind};

/// Deep equality: numbers by value, objects regardless of key order.
pub(super) fn equal(left: &DocNode, right: &DocNode) -> bool {
    if left.kind != right.kind {
        return false;
    }
    match left.kind {
        Kind::Number => number(left) == number(right),
        Kind::Array => equal_items(&left.items, &right.items),
        Kind::Object => equal_entries(left, right),
        _ => left.text == right.text,
    }
}

fn equal_items(left: &[DocNode], right: &[DocNode]) -> bool {
    left.len() == right.len() && left.iter().zip(right).all(|(a, b)| equal(a, b))
}

fn equal_entries(left: &DocNode, right: &DocNode) -> bool {
    left.entries.len() == right.entries.len()
        && left
            .entries
            .iter()
            .all(|entry| right.get(&entry.key).is_some_and(|other| equal(&entry.value, other)))
}

/// The numeric value of a number node; not a number when the text is not one.
pub(super) fn number(node: &DocNode) -> f64 {
    node.text.replace('_', "").parse().unwrap_or(f64::NAN)
}

/// Whether a number node holds a whole number.
pub(super) fn is_integer(node: &DocNode) -> bool {
    let value = number(node);
    value.is_finite() && value == value.round_ties_even()
}

/// The count of Unicode code points of a string, which is what `minLength` counts.
pub(super) fn length(text: &str) -> usize {
    text.chars().count()
}

/// A key under which equal scalars collide, numbers by value.
pub(super) fn canonical(node: &DocNode, fallback: String) -> String {
    if node.kind == Kind::Number {
        format!("number:{}", show(number(node)))
    } else {
        fallback
    }
}

/// JSON pointer segment escaping.
pub(super) fn escape(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// Prints a number as Java prints a double: a whole number without a fraction.
pub(super) fn show(value: f64) -> String {
    if value == value.round_ties_even() && value.is_finite() {
        return format!("{}", value as i64);
    }
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    fractional(value)
}

const PLAIN_LOW: f64 = 1e-3;
const PLAIN_HIGH: f64 = 1e7;

fn fractional(value: f64) -> String {
    let magnitude = value.abs();
    if (PLAIN_LOW..PLAIN_HIGH).contains(&magnitude) {
        return format!("{value}");
    }
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let mantissa = if mantissa.contains('.') {
        mantissa.to_owned()
    } else {
        format!("{mantissa}.0")
    };
    format!("{mantissa}E{exponent}")
}

/// Whether the node is present and the boolean `true`.
pub(super) fn is_true(node: Option<&DocNode>) -> bool {
    node.is_some_and(|flag| flag.kind == Kind::Boolean && flag.text == "true")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::document::parse_doc_node;

    fn node(text: &str) -> DocNode {
        parse_doc_node("a.yaml", &format!("x: {text}\n"))
            .expect("valid yaml")
            .get("x")
            .expect("x")
            .clone()
    }

    #[test]
    fn equality_ignores_key_order_and_number_spelling() {
        assert!(equal(&node("{a: 1, b: [1.0]}"), &node("{b: [1], a: 1.0}")));
        assert!(!equal(&node("[1]"), &node("[1, 2]")));
    }

    #[test]
    fn numbers_print_like_java() {
        assert_eq!(show(5.0), "5");
        assert_eq!(show(1.5), "1.5");
        assert_eq!(show(1.0e-5), "1.0E-5");
        assert_eq!(show(12_345_678.5), "1.23456785E7");
    }
}
