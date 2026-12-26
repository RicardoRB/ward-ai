//! The `exclude-paths` globs of a secrets check: `**`, `*`, `?` and `{a,b}`; no character classes.

use crate::domain::path_glob::translate;
use regex::Regex;

/// A regex that matches a whole root-relative path the glob names.
///
/// # Errors
/// Fails with a reason when the glob has unbalanced braces or a character class.
pub fn exclude_glob(glob: &str) -> Result<Regex, String> {
    translate(glob, |c, _| matches!(c, '[' | ']').then(|| Err("character classes are not supported".to_owned())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_question_marks_alternatives_and_double_star_segments_translate() {
        crate::domain::path_glob::shared_rules_hold(exclude_glob);
    }

    #[test]
    fn unbalanced_braces_and_classes_are_refused() {
        assert_eq!(exclude_glob("{a").unwrap_err(), "unbalanced braces");
        assert_eq!(exclude_glob("a}").unwrap_err(), "unbalanced braces");
        assert_eq!(exclude_glob("[a]").unwrap_err(), "character classes are not supported");
    }
}
