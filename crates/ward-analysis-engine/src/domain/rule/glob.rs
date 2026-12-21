//! The `exclude-paths` globs of `ward-rules.toml`, and the capturing globs of
//! `ward-architecture.toml`.
use crate::domain::regex::{JavaRegex, RegexError};
use std::collections::BTreeMap;
use ward_analysis_api::domain::error::InvalidArgument;

/// The characters of a `**` wildcard.
const DOUBLE_STAR_LEN: usize = 2;

/// How a glob token reads as a regular expression.
fn translate(token: char, depth: i32) -> String {
    match token {
        '?' => "[^/]".to_owned(),
        '{' => "(?:".to_owned(),
        '}' => ")".to_owned(),
        ',' if depth > 0 => "|".to_owned(),
        ',' => ",".to_owned(),
        other => escape(other),
    }
}

fn escape(c: char) -> String {
    if c.is_ascii_alphanumeric() {
        c.to_string()
    } else {
        format!("\\x{{{:x}}}", u32::from(c))
    }
}

/// Compiles an `exclude-paths` glob into a regex over a project-relative path with `/`.
///
/// The regex must match the whole path, so a caller only asks `is_match`.
/// `*` matches within a directory, `**` across directories (`**/` also matches none), `?` one character and `{a,b}` either
/// text; character classes are not supported.
///
/// # Errors
/// Fails when the glob has unbalanced braces or a character class; the inner error is the regex
/// failure that cannot happen for a translated glob.
pub fn exclude_glob(glob: &str) -> Result<JavaRegex, InvalidArgument> {
    compile(glob, &mut None)
}

/// Like [`exclude_glob`], but `{name}` (a name with no comma) captures one folder or file name.
///
/// A second `{name}` of the same glob must repeat it. The names come in the order of their first
/// use, which is the order of the regex groups.
///
/// # Errors
/// As [`exclude_glob`].
pub fn capture_glob(glob: &str) -> Result<(JavaRegex, Vec<String>), InvalidArgument> {
    let mut names = Some(Vec::new());
    let regex = compile(glob, &mut names)?;
    Ok((regex, names.unwrap_or_default()))
}

/// The capture names `{name}` of `text`, in order of use, without repeats.
#[must_use]
pub fn capture_names(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut names: Vec<String> = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        if let Some((name, length)) = capture_at(&chars[at..]) {
            if !names.contains(&name) {
                names.push(name);
            }
            at += length;
        } else {
            at += 1;
        }
    }
    names
}

/// `text` with each `{name}` that `values` holds replaced by its value; other text stays.
#[must_use]
pub fn substitute_captures(text: &str, values: &BTreeMap<String, String>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        match capture_at(&chars[at..]).and_then(|(name, length)| values.get(&name).map(|value| (value, length))) {
            Some((value, length)) => {
                out.push_str(value);
                at += length;
            }
            None => {
                out.push(chars[at]);
                at += 1;
            }
        }
    }
    out
}

/// The name and the length of a `{name}` that starts `chars`.
fn capture_at(chars: &[char]) -> Option<(String, usize)> {
    if chars.first() != Some(&'{') {
        return None;
    }
    let end = chars.iter().position(|c| *c == '}')?;
    let name: String = chars[1..end].iter().collect();
    let identifier = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    identifier.then_some((name, end + 1))
}

/// The first use of a name opens a group; a later use repeats what the group took.
fn capture_group(names: &mut Vec<String>, name: String) -> String {
    match names.iter().position(|known| *known == name) {
        Some(index) => format!("(?:\\{})", index + 1),
        None => {
            names.push(name);
            "([^/*?{},\\[\\]]+)".to_owned()
        }
    }
}

fn compile(glob: &str, names: &mut Option<Vec<String>>) -> Result<JavaRegex, InvalidArgument> {
    let mut regex = String::new();
    let mut depth: i32 = 0;
    let chars: Vec<char> = glob.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c == '[' || c == ']' {
            return Err(InvalidArgument::new("character classes are not supported"));
        }
        if c == '*' {
            let double = chars.get(at + 1) == Some(&'*');
            at += 1 + usize::from(double);
            // `**/` at the start of a segment also matches no directory: `a/**/b` selects `a/b`.
            let zero_dirs = double && chars.get(at) == Some(&'/') && (at == DOUBLE_STAR_LEN || chars[at - DOUBLE_STAR_LEN - 1] == '/');
            at += usize::from(zero_dirs);
            regex.push_str(if zero_dirs { "(?:.*/)?" } else if double { ".*" } else { "[^/]*" });
            continue;
        }
        if let (Some(known), Some((name, length))) = (names.as_mut(), capture_at(&chars[at..])) {
            regex.push_str(&capture_group(known, name));
            at += length;
            continue;
        }
        at += 1;
        depth += i32::from(c == '{') - i32::from(c == '}');
        if depth < 0 {
            return Err(InvalidArgument::new("unbalanced braces"));
        }
        regex.push_str(&translate(c, depth));
    }
    if depth > 0 {
        return Err(InvalidArgument::new("unbalanced braces"));
    }
    JavaRegex::new(&format!("\\A(?:{regex})\\z")).map_err(|error: RegexError| InvalidArgument::new(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capture_glob_takes_one_folder_name_and_a_repeat_must_match() {
        let (regex, names) = capture_glob("app/{feature}/**/{feature}Api.java").unwrap();
        assert_eq!(names, ["feature"]);
        assert_eq!(regex.whole_captures("app/a/x/aApi.java").map(|found| found.text(1).to_owned()).as_deref(), Some("a"));
        assert!(regex.whole_captures("app/a/x/bApi.java").is_none());
        assert!(exclude_glob("app/{feature}/x").unwrap().is_match("app/feature/x"));
    }

    #[test]
    fn a_double_star_segment_matches_zero_one_or_several_directories() {
        let at = |glob: &str, path: &str| exclude_glob(glob).unwrap().is_match(path);
        for path in ["a/b.java", "a/x/b.java", "a/x/y/b.java"] {
            assert!(at("a/**/b.java", path), "{path}");
        }
        for path in ["b.java", "x/b.java", "x/y/b.java"] {
            assert!(at("**/b.java", path), "{path}");
        }
        assert!(at("**/s/**/m/**/A.java", "s/m/A.java"));
        assert!(at("**/s/**/m/**/A.java", "p/s/q/m/r/t/A.java"));
        assert!(at("a/**", "a/x/y"));
        assert!(at("**", "a/b"));
        assert!(!at("a/**/b.java", "ab.java"));
        assert!(!at("a/**/b.java", "a/xb.java"));
        assert!(!at("**/b.java", "xb.java"));
        assert!(!at("a/**/b.java", "c/a/b.java"));
    }

    #[test]
    fn captures_are_listed_and_substituted_but_an_alternation_is_not_one() {
        assert_eq!(capture_names("{a}/{b,c}/{a}{d}"), ["a", "d"]);
        let values = BTreeMap::from([("a".to_owned(), "x".to_owned())]);
        assert_eq!(substitute_captures("{a}/{b}/{a}", &values), "x/{b}/x");
    }
}
