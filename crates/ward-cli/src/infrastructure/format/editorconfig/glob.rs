//! The globs of `.editorconfig` section headers, as regular expressions over a relative path.

use crate::domain::config::WardError;
use regex::Regex;

const ANY_NAME: &str = "[^/]*";
const ANY_CHARACTER: &str = "[^/]";
const ANY_PATH: &str = ".*";
const ANY_FOLDERS: &str = "(?:.*/)?";

/// Compiles a section header: a glob with a slash is anchored at the folder of the file, one
/// without matches in any folder.
pub(super) fn compile(glob: &str) -> Result<Regex, WardError> {
    let body = if glob.contains('/') {
        translate(glob.strip_prefix('/').unwrap_or(glob))
    } else {
        format!("{ANY_FOLDERS}{}", translate(glob))
    };
    Regex::new(&format!("^(?:{body})$")).map_err(|_| WardError::new(format!("Invalid glob [{glob}] in .editorconfig.")))
}

fn translate(glob: &str) -> String {
    let chars: Vec<char> = glob.chars().collect();
    let mut regex = String::new();
    let mut index = 0;
    while index < chars.len() {
        index = translate_at(&chars, index, &mut regex);
    }
    regex
}

fn translate_at(glob: &[char], index: usize, regex: &mut String) -> usize {
    match glob[index] {
        '*' => translate_stars(glob, index, regex),
        '?' => append(regex, ANY_CHARACTER, index),
        '[' => translate_class(glob, index, regex),
        '{' => translate_braces(glob, index, regex),
        '\\' => translate_escape(glob, index, regex),
        other => append_literal(regex, other, index),
    }
}

fn translate_stars(glob: &[char], index: usize, regex: &mut String) -> usize {
    if glob.get(index + 1) != Some(&'*') {
        return append(regex, ANY_NAME, index);
    }
    let after = index + 2;
    if glob.get(after) == Some(&'/') {
        regex.push_str(ANY_FOLDERS);
        return after + 1;
    }
    regex.push_str(ANY_PATH);
    after
}

fn translate_escape(glob: &[char], index: usize, regex: &mut String) -> usize {
    match glob.get(index + 1) {
        Some(next) => append_literal(regex, *next, index + 1),
        None => append_literal(regex, '\\', index),
    }
}

fn translate_class(glob: &[char], index: usize, regex: &mut String) -> usize {
    let Some(close) = glob[index + 1..].iter().position(|c| *c == ']').map(|at| index + 1 + at) else {
        return append_literal(regex, '[', index);
    };
    let body = &glob[index + 1..close];
    let negated = body.first() == Some(&'!');
    let members = if negated { &body[1..] } else { body };
    if members.is_empty() {
        return append_literal(regex, '[', index);
    }
    regex.push_str(if negated { "[^/" } else { "[" });
    members.iter().for_each(|member| append_class_member(regex, *member));
    regex.push(']');
    close + 1
}

fn translate_braces(glob: &[char], index: usize, regex: &mut String) -> usize {
    let Some(close) = matching_brace(glob, index) else {
        return append_literal(regex, '{', index);
    };
    let inner: String = glob[index + 1..close].iter().collect();
    let parts = top_level_parts(&inner);
    if let Some(range) = numeric_range(&inner) {
        regex.push_str(&range);
    } else if parts.len() > 1 {
        let alternatives: Vec<String> = parts.iter().map(|part| translate(part)).collect();
        regex.push_str(&format!("(?:{})", alternatives.join("|")));
    } else {
        regex.push_str(&format!("\\{{{}\\}}", translate(&inner)));
    }
    close + 1
}

fn append_class_member(regex: &mut String, member: char) {
    if member.is_alphanumeric() || member == '-' {
        regex.push(member);
    } else {
        regex.push_str(&regex::escape(&member.to_string()));
    }
}

fn append_literal(regex: &mut String, literal: char, index: usize) -> usize {
    if literal.is_alphanumeric() {
        regex.push(literal);
    } else {
        regex.push_str(&regex::escape(&literal.to_string()));
    }
    index + 1
}

fn append(regex: &mut String, piece: &str, index: usize) -> usize {
    regex.push_str(piece);
    index + 1
}

/// The index of the brace that closes the one at `open`.
fn matching_brace(glob: &[char], open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (index, current) in glob.iter().enumerate().skip(open + 1) {
        match current {
            '{' => depth += 1,
            '}' if depth == 0 => return Some(index),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The parts of a brace body between the commas that are not inside a nested brace.
fn top_level_parts(inner: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0_i32;
    for c in inner.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    parts.push(current);
    parts
}

/// `{1..3}` as `(?:1|2|3)`, or none when the body is not two numbers around `..`.
fn numeric_range(inner: &str) -> Option<String> {
    let bounds: Vec<&str> = inner.split("..").collect();
    let [first, second] = bounds[..] else {
        return None;
    };
    let (first, second) = (number(first)?, number(second)?);
    let numbers: Vec<String> = (first.min(second)..=first.max(second)).map(|n| n.to_string()).collect();
    Some(format!("(?:{})", numbers.join("|")))
}

/// Most digits of a number in a range such as `{1..9}`; more could overflow an `i32`.
const MAX_NUMBER_DIGITS: usize = 9;

/// An optional minus and one to nine digits.
fn number(text: &str) -> Option<i32> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let valid = (1..=MAX_NUMBER_DIGITS).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    valid.then(|| text.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(glob: &str, path: &str) -> bool {
        compile(glob).unwrap().is_match(path)
    }

    #[test]
    fn a_name_without_a_slash_matches_in_every_folder() {
        assert!(matches("*.py", "a.py") && matches("*.py", "src/a/b.py") && !matches("*.py", "a.pyc"));
        assert!(matches("*", "x") && matches("a?c", "abc") && !matches("a?c", "a/c"));
    }

    #[test]
    fn a_glob_with_a_slash_is_anchored() {
        assert!(matches("src/*.py", "src/a.py") && !matches("src/*.py", "x/src/a.py") && !matches("src/*.py", "src/a/b.py"));
        assert!(matches("/src/*.py", "src/a.py"));
        assert!(matches("src/**.py", "src/a/b.py") && matches("src/**/b.py", "src/b.py") && matches("src/**/b.py", "src/a/c/b.py"));
    }

    #[test]
    fn classes_braces_and_escapes() {
        assert!(matches("[abc].py", "b.py") && !matches("[abc].py", "d.py") && matches("[!abc].py", "d.py"));
        assert!(!matches("[!abc].py", "a.py") && !matches("[!a].py", "/.py") && matches("[a-c].py", "b.py"));
        assert!(matches("*.{py,pyi}", "a.pyi") && matches("*.{py,pyi}", "a.py") && !matches("*.{py,pyi}", "a.rs"));
        assert!(matches("f{1..3}.py", "f2.py") && matches("f{3..1}.py", "f1.py") && !matches("f{1..3}.py", "f4.py"));
        assert!(matches("{one}.py", "{one}.py") && matches("a\\*b", "a*b") && matches("a\\", "a\\"));
        assert!(matches("{a,{b,c}}.py", "c.py") && matches("[[].py", "[.py") && matches("[].py", "[].py"));
    }

    #[test]
    fn unbalanced_syntax_is_literal() {
        assert!(matches("a{b", "a{b") && matches("[abc", "[abc") && matches("a[]b", "a[]b") && matches("a.b", "a.b"));
        assert!(!matches("a.b", "axb"));
    }

    #[test]
    fn the_range_needs_two_numbers() {
        assert_eq!(numeric_range("1..3").as_deref(), Some("(?:1|2|3)"));
        assert_eq!(numeric_range("-1..1").as_deref(), Some("(?:-1|0|1)"));
        assert_eq!(numeric_range("a..3"), None);
        assert_eq!(numeric_range("1..2..3"), None);
        assert_eq!(numeric_range("1234567890..3"), None);
    }
}
