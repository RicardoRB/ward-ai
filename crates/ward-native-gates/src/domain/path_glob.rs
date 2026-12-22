//! The globs of workspaces and coverage reports, as `java.nio` reads them: `**`, `*`, `?`,
//! `{a,b}`, `[abc]`, `[a-z]`, `[!a]` and `\` to escape. The `exclude-paths` globs of the rule
//! files keep their own reading (no character classes), see `secrets::exclude_glob`.

use regex::Regex;
use std::iter::Peekable;
use std::str::Chars;

/// A regex that matches a whole root-relative path the glob names.
///
/// # Errors
/// Fails with a reason when the glob has unbalanced braces or an unclosed character class.
pub fn path_glob(glob: &str) -> Result<Regex, String> {
    translate(glob, |c, chars| match c {
        '[' => Some(class(chars)),
        '\\' => Some(Ok(regex::escape(&chars.next().unwrap_or('\\').to_string()))),
        _ => None,
    })
}

/// The regex of `glob` read with the shared rules of `**`, `*`, `?` and `{a,b}`; `special` reads
/// a character before them and answers its regex, or `None` to leave it to the shared rules.
///
/// # Errors
/// Fails with a reason when the glob has unbalanced braces, or `special` refuses a character.
pub(crate) fn translate(
    glob: &str,
    special: impl Fn(char, &mut Peekable<Chars<'_>>) -> Option<Result<String, String>>,
) -> Result<Regex, String> {
    let mut out = String::from("^");
    let mut depth = 0_i32;
    let mut chars = glob.chars().peekable();
    let mut previous: Option<char> = None;
    while let Some(c) = chars.next() {
        let segment_start = previous.is_none_or(|p| p == '/');
        previous = Some(c);
        if let Some(piece) = special(c, &mut chars) {
            out.push_str(&piece?);
            continue;
        }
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
            other => out.push_str(&regex::escape(&other.to_string())),
        }
    }
    if depth > 0 {
        return Err("unbalanced braces".to_owned());
    }
    out.push('$');
    Regex::new(&out).map_err(|error| error.to_string())
}

/// The regex of a character class whose `[` was just read; `[!x]` negates, and a class never
/// matches `/`.
fn class(chars: &mut Peekable<Chars<'_>>) -> Result<String, String> {
    let mut out = String::from("[");
    if chars.next_if_eq(&'!').is_some() {
        out.push_str("^/");
    }
    let mut first = true;
    for c in chars.by_ref() {
        match c {
            ']' if !first => {
                out.push(']');
                return Ok(out);
            }
            '-' if !first => out.push('-'),
            other => out.push_str(&regex::escape(&other.to_string())),
        }
        first = false;
    }
    Err("unclosed character class".to_owned())
}

/// What every reading of the globs shares: `*`, `?`, `{a,b}` and `**` with the glob of `build`.
#[cfg(test)]
pub(crate) fn shared_rules_hold(build: fn(&str) -> Result<Regex, String>) {
    let glob = build("a/**/b?.{rs,toml}").expect("valid");
    assert!(glob.is_match("a/x/y/bz.rs") && glob.is_match("a/bz.toml"));
    assert!(!glob.is_match("a/x/bz.py"));
    assert!(!build("*.rs").expect("valid").is_match("src/a.rs"));
    assert!(build("x,y").expect("valid").is_match("x,y"));
    assert!(!build("x,y").expect("valid").is_match("x") && !build("x,y").expect("valid").is_match("y"), "a comma outside braces is a literal comma");
    let at = |glob: &str, path: &str| build(glob).unwrap().is_match(path);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_question_marks_alternatives_and_double_star_segments_translate() {
        super::shared_rules_hold(path_glob);
    }

    #[test]
    fn unbalanced_braces_and_unclosed_classes_are_refused() {
        assert_eq!(path_glob("{a").unwrap_err(), "unbalanced braces");
        assert_eq!(path_glob("a}").unwrap_err(), "unbalanced braces");
        assert_eq!(path_glob("[a").unwrap_err(), "unclosed character class");
    }

    #[test]
    fn character_classes_ranges_negation_and_escapes_translate() {
        let class = path_glob("pkg-[ab]/x").expect("valid");
        assert!(class.is_match("pkg-a/x") && class.is_match("pkg-b/x") && !class.is_match("pkg-c/x"));
        let range = path_glob("v[0-9]").expect("valid");
        assert!(range.is_match("v7") && !range.is_match("va"));
        let negated = path_glob("a[!x]").expect("valid");
        assert!(negated.is_match("ab") && !negated.is_match("ax") && !negated.is_match("a/"));
        assert!(path_glob("[]a]").expect("valid").is_match("]"));
        assert!(path_glob("a\\*b").expect("valid").is_match("a*b"));
        assert!(!path_glob("a\\*b").expect("valid").is_match("axb"));
    }
}
