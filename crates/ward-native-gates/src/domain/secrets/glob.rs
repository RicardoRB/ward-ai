//! The `exclude-paths` globs of a secrets check: `**`, `*`, `?` and `{a,b}`; no character classes.

use regex::Regex;

/// A regex that matches a whole root-relative path the glob names.
///
/// # Errors
/// Fails with a reason when the glob has unbalanced braces or a character class.
pub fn exclude_glob(glob: &str) -> Result<Regex, String> {
    let mut out = String::from("^");
    let mut depth = 0_i32;
    let mut chars = glob.chars().peekable();
    let mut previous: Option<char> = None;
    while let Some(c) = chars.next() {
        let segment_start = previous.is_none_or(|p| p == '/');
        previous = Some(c);
        match c {
            '*' if chars.peek() == Some(&'*') => {
                chars.next();
                // Same reading as the rule globs: `**/` at the start of a segment also matches no directory.
                if segment_start && chars.next_if_eq(&'/').is_some() {
                    previous = Some('/');
                    out.push_str("(?:.*/)?");
                } else {
                    out.push_str(".*");
                }
            }
            '*' => out.push_str("[^/]*"),
            '?' => out.push_str("[^/]"),
            '{' => {
                depth += 1;
                out.push_str("(?:");
            }
            '}' => {
                depth -= 1;
                if depth < 0 {
                    return Err("unbalanced braces".to_owned());
                }
                out.push(')');
            }
            ',' if depth > 0 => out.push('|'),
            '[' | ']' => return Err("character classes are not supported".to_owned()),
            other => out.push_str(&regex::escape(&other.to_string())),
        }
    }
    if depth > 0 {
        return Err("unbalanced braces".to_owned());
    }
    out.push('$');
    Regex::new(&out).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_question_marks_and_alternatives_translate() {
        let glob = exclude_glob("a/**/b?.{rs,toml}").expect("valid");
        assert!(glob.is_match("a/x/y/bz.rs") && glob.is_match("a/bz.toml"));
        assert!(!glob.is_match("a/x/bz.py"));
        assert!(!exclude_glob("*.rs").expect("valid").is_match("src/a.rs"));
        assert!(exclude_glob("x,y").expect("valid").is_match("x,y"));
    }

    #[test]
    fn a_double_star_segment_matches_zero_one_or_several_directories() {
        let at = |glob: &str, path: &str| exclude_glob(glob).unwrap().is_match(path);
        for path in ["a/b.txt", "a/x/b.txt", "a/x/y/b.txt"] {
            assert!(at("a/**/b.txt", path), "{path}");
        }
        for path in ["b.txt", "x/b.txt", "x/y/b.txt"] {
            assert!(at("**/b.txt", path), "{path}");
        }
        assert!(at("**/s/**/m/**/A.java", "s/m/A.java"));
        assert!(at("**/s/**/m/**/A.java", "p/s/q/m/r/t/A.java"));
        assert!(at("a/**", "a/x/y") && at("**", "a/b"));
        assert!(!at("a/**/b.txt", "ab.txt") && !at("a/**/b.txt", "a/xb.txt"));
        assert!(!at("**/b.txt", "xb.txt") && !at("a/**/b.txt", "c/a/b.txt"));
    }

    #[test]
    fn unbalanced_braces_and_classes_are_refused() {
        assert_eq!(exclude_glob("{a").unwrap_err(), "unbalanced braces");
        assert_eq!(exclude_glob("a}").unwrap_err(), "unbalanced braces");
        assert_eq!(exclude_glob("[a]").unwrap_err(), "character classes are not supported");
    }
}
