//! The values of `.editorconfig` keys and the errors for a wrong one.

use crate::domain::config::WardError;
use std::collections::BTreeMap;

/// The most digits a whole number may have, so that it fits an `int`.
const MAX_DIGITS: usize = 9;

/// The effective settings of a file by key.
pub(super) type Effective = BTreeMap<String, Setting>;

/// A value with the place that set it, for the message of a wrong one.
#[derive(Debug, Clone)]
pub(super) struct Setting {
    pub(super) value: String,
    pub(super) path: String,
    pub(super) section: String,
}

impl Setting {
    pub(super) fn invalid(&self, key: &str, reason: &str) -> WardError {
        invalid(&self.path, &self.section, key, reason)
    }
}

pub(super) fn invalid(path: &str, section: &str, key: &str, reason: &str) -> WardError {
    WardError::new(format!("Invalid formatting option in {path}, section [{section}], key {key}: {reason}."))
}

/// A `true` or `false` setting, or the fallback when the key is not set.
pub(super) fn flag(effective: &Effective, key: &str, fallback: bool) -> Result<bool, WardError> {
    match effective.get(key) {
        None => Ok(fallback),
        Some(setting) => match setting.value.as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(setting.invalid(key, "supported values are true, false")),
        },
    }
}

/// A whole number of at least `minimum`, or the fallback when the key is not set.
pub(super) fn number_or(effective: &Effective, key: &str, minimum: i32, fallback: i32) -> Result<i32, WardError> {
    effective.get(key).map_or(Ok(fallback), |setting| whole(setting, key, minimum))
}

/// The number a setting holds: one to nine digits, at least `minimum`.
pub(super) fn whole(setting: &Setting, key: &str, minimum: i32) -> Result<i32, WardError> {
    let value = &setting.value;
    let digits = (1..=MAX_DIGITS).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit());
    match value.parse::<i32>() {
        Ok(number) if digits && number >= minimum => Ok(number),
        _ => Err(setting.invalid(key, &format!("expected a whole number of at least {minimum}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(in crate::infrastructure::format) fn effective(pairs: &[(&str, &str)]) -> Effective {
        pairs
            .iter()
            .map(|(key, value)| {
                let setting = Setting { value: (*value).to_owned(), path: ".editorconfig".to_owned(), section: "*".to_owned() };
                ((*key).to_owned(), setting)
            })
            .collect()
    }

    #[test]
    fn a_flag_is_true_false_or_the_fallback() {
        let set = effective(&[("a", "true"), ("b", "false"), ("c", "maybe")]);
        assert_eq!((flag(&set, "a", false), flag(&set, "b", true), flag(&set, "d", true)), (Ok(true), Ok(false), Ok(true)));
        assert_eq!(
            flag(&set, "c", true).unwrap_err().0,
            "Invalid formatting option in .editorconfig, section [*], key c: supported values are true, false."
        );
    }

    #[test]
    fn a_whole_number_has_nine_digits_at_most_and_a_minimum() {
        let set = effective(&[("a", "12"), ("b", "0"), ("c", "1234567890"), ("d", "-1"), ("e", "x")]);
        assert_eq!((number_or(&set, "a", 1, 9), number_or(&set, "f", 1, 9)), (Ok(12), Ok(9)));
        assert_eq!(number_or(&set, "b", 0, 9), Ok(0));
        for key in ["b", "c", "d", "e"] {
            let error = number_or(&set, key, 1, 9).unwrap_err().0;
            assert!(error.ends_with(&format!("key {key}: expected a whole number of at least 1.")), "{error}");
        }
    }
}
