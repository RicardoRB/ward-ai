//! The `exclude-paths` globs of `ward-rules.toml`.
use crate::domain::regex::{JavaRegex, RegexError};
use ward_analysis_api::domain::error::InvalidArgument;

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

/// Compiles an `exclude-paths` glob into a regex over a project-relative path with `/`. The regex
/// must match the whole path, so a caller only asks `is_match`.
/// `*` matches within a directory, `**` across directories, `?` one character and `{a,b}` either
/// text; character classes are not supported.
///
/// # Errors
/// Fails when the glob has unbalanced braces or a character class; the inner error is the regex
/// failure that cannot happen for a translated glob.
pub fn exclude_glob(glob: &str) -> Result<JavaRegex, InvalidArgument> {
    let mut regex = String::new();
    let mut depth: i32 = 0;
    let mut chars = glob.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '[' || c == ']' {
            return Err(InvalidArgument::new("character classes are not supported"));
        }
        if c == '*' {
            let double = chars.next_if_eq(&'*').is_some();
            regex.push_str(if double { ".*" } else { "[^/]*" });
            continue;
        }
        depth += i32::from(c == '{') - i32::from(c == '}');
        if depth < 0 {
            return Err(InvalidArgument::new("unbalanced braces"));
        }
        regex.push_str(&translate(c, depth));
    }
    if depth > 0 {
        return Err(InvalidArgument::new("unbalanced braces"));
    }
    JavaRegex::new(&format!("\\A(?:{regex})\\z"))
        .map_err(|error: RegexError| InvalidArgument::new(error.to_string()))
}
