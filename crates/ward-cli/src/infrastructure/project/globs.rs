//! Matches a workspace member directory against workspace glob patterns relative to its root, with
//! the syntax of Java's `glob:` path matcher: `*` stays in one name, `**` crosses names, `?`, `[..]`
//! and `{a,b}`.

use regex::Regex;
use std::path::Path;

/// Whether `candidate`, a directory below `root`, matches one of the `patterns`; the root never does.
pub fn matches_any(patterns: &[String], root: &Path, candidate: &Path) -> bool {
    if root == candidate {
        return false;
    }
    let Ok(relative) = candidate.strip_prefix(root) else {
        return false;
    };
    let relative = relative.to_string_lossy().replace('\\', "/");
    patterns.iter().any(|pattern| {
        let glob = pattern.strip_prefix("./").unwrap_or(pattern);
        let glob = glob.strip_suffix('/').unwrap_or(glob);
        regex_of(glob).is_some_and(|regex| regex.is_match(&relative))
    })
}

fn regex_of(glob: &str) -> Option<Regex> {
    let mut out = String::from("^");
    let mut chars = glob.chars().peekable();
    let mut braces = 0;
    while let Some(c) = chars.next() {
        match c {
            '*' if chars.peek() == Some(&'*') => {
                chars.next();
                out.push_str(".*");
            }
            '*' => out.push_str("[^/]*"),
            '?' => out.push_str("[^/]"),
            '{' => {
                braces += 1;
                out.push_str("(?:");
            }
            '}' if braces > 0 => {
                braces -= 1;
                out.push(')');
            }
            ',' if braces > 0 => out.push('|'),
            '[' if chars.peek() == Some(&'!') => {
                chars.next();
                out.push_str("[^");
            }
            '[' => out.push('['),
            ']' => out.push(']'),
            '\\' => out.push_str(&regex::escape(&chars.next().map(String::from).unwrap_or_default())),
            other => out.push_str(&regex::escape(&other.to_string())),
        }
    }
    out.push('$');
    Regex::new(&out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(pattern: &str, member: &str) -> bool {
        matches_any(&[pattern.to_owned()], Path::new("/r"), &Path::new("/r").join(member))
    }

    #[test]
    fn a_star_stays_in_one_name_and_two_stars_cross_names() {
        assert!(matches("packages/*", "packages/a"));
        assert!(!matches("packages/*", "packages/a/b"));
        assert!(matches("packages/**", "packages/a/b"));
        assert!(matches("./apps/*/", "apps/web"));
    }

    #[test]
    fn braces_classes_and_the_root_follow_the_java_matcher() {
        assert!(matches("{a,b}/x", "b/x"));
        assert!(matches("p[12]", "p2") && !matches("p[12]", "p3"));
        assert!(matches("?", "a") && !matches("?", "ab"));
        assert!(matches("crates/[!.]*", "crates/a") && !matches("crates/[!.]*", "crates/.ward"));
        assert!(!matches_any(&["*".to_owned()], Path::new("/r"), Path::new("/r")));
        assert!(!matches_any(&["*".to_owned()], Path::new("/r"), Path::new("/other/a")));
    }
}
