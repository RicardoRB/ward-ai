//! Build scripts, whose environment holds the variables that Cargo sets from the manifest and the
//! build plan: they come from the developer's own build, not from a request.
use crate::domain::trees::{child, children, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The radix of hexadecimal digits.
const HEX_RADIX: u32 = 16;

/// The characters of `\xNN` after the backslash: the `x` and two digits.
const HEX_ESCAPE_LENGTH: usize = 3;

/// The most digits of a `\u{..}` escape.
const MAX_UNICODE_DIGITS: usize = 6;

/// The characters of a `\u{..}` escape besides its digits: `u`, `{` and `}`.
const UNICODE_ESCAPE_DELIMITERS: usize = 3;

// shortcut: a script is the file named build.rs; a custom `build = "..."` path in the manifest is
// not read, so upgrade when a script with another name is reported.
const SCRIPT_NAME: &str = "build.rs";
const CARGO_NAMES: [&str; 12] = [
    "OUT_DIR",
    "TARGET",
    "HOST",
    "NUM_JOBS",
    "OPT_LEVEL",
    "PROFILE",
    "DEBUG",
    "RUSTC",
    "RUSTDOC",
    "RUSTC_WRAPPER",
    "RUSTC_WORKSPACE_WRAPPER",
    "RUSTC_LINKER",
];
const CARGO_PREFIXES: [&str; 2] = ["CARGO_", "DEP_"];

/// Whether the file at `path` is a build script.
pub(super) fn is_build_script(path: &str) -> bool {
    path.replace('\\', "/").rsplit('/').next() == Some(SCRIPT_NAME)
}

/// Whether `call` reads, with `env::var` or `env::var_os`, a variable that Cargo sets for build
/// scripts and names it as a string literal.
pub(super) fn reads_cargo_variable(call: &SyntaxNode) -> bool {
    let callee: String = text(&call.children[0]).split_whitespace().collect();
    let env_read = ["env::var", "env::var_os"]
        .iter()
        .any(|read| callee == *read || callee.ends_with(&format!("::{read}")));
    let Some(params) = child(call, "callParams").filter(|_| env_read) else {
        return false;
    };
    let arguments: Vec<&SyntaxNode> = children(params, "expression").collect();
    let [argument] = arguments.as_slice() else {
        return false;
    };
    string_value(&text(argument)).is_some_and(|name| {
        CARGO_NAMES.contains(&name.as_str()) || CARGO_PREFIXES.iter().any(|p| name.starts_with(p))
    })
}

/// The value of the literal `source`, or `None` when it is not a plain or raw string.
pub(super) fn string_value(source: &str) -> Option<String> {
    if let Some(raw) = source.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        let fence = "#".repeat(hashes);
        return raw
            .strip_prefix(&format!("{fence}\""))
            .and_then(|body| body.strip_suffix(&format!("\"{fence}")))
            .map(str::to_owned);
    }
    let body = source.strip_prefix('"')?.strip_suffix('"')?;
    unescape(body)
}

fn unescape(body: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = body;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if c != '\\' {
            out.push(c);
            continue;
        }
        let used = escape(rest, &mut out)?;
        rest = &rest[used..];
    }
    Some(out)
}

/// Appends the character that the escape at the start of `rest` stands for; the bytes it used.
fn escape(rest: &str, out: &mut String) -> Option<usize> {
    let first = rest.chars().next()?;
    if let Some(at) = "nrt\\0'\"".find(first) {
        out.push("\n\r\t\\\0'\"".chars().nth(at)?);
        return Some(1);
    }
    let after_newline = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n'));
    if let Some(after) = after_newline {
        return Some(rest.len() - after.trim_start().len());
    }
    if let Some(hex) = rest.strip_prefix('x').filter(|h| h.len() >= 2 && h.is_char_boundary(2)) {
        let value = u8::from_str_radix(&hex[..2], HEX_RADIX).ok().filter(|v| *v < 0x80)?;
        out.push(char::from(value));
        return Some(HEX_ESCAPE_LENGTH);
    }
    let digits = rest.strip_prefix("u{")?;
    let close = digits.find('}').filter(|c| (1..=MAX_UNICODE_DIGITS).contains(c))?;
    out.push(char::from_u32(u32::from_str_radix(&digits[..close], HEX_RADIX).ok()?)?);
    Some(close + UNICODE_ESCAPE_DELIMITERS)
}

#[cfg(test)]
mod tests {
    use super::{is_build_script, string_value};

    #[test]
    fn reads_plain_raw_and_escaped_literals() {
        assert_eq!(string_value(r#""OUT_\x44IR""#).as_deref(), Some("OUT_DIR"));
        assert_eq!(string_value(r#""a\u{42}\n\"""#).as_deref(), Some("aB\n\""));
        assert_eq!(string_value("\"a\\\n   b\"").as_deref(), Some("ab"));
        assert_eq!(string_value(r###"r##"x"y"##"###).as_deref(), Some("x\"y"));
        assert_eq!(string_value(r#""\x80""#), None);
        assert_eq!(string_value(r#""\q""#), None);
        assert_eq!(string_value("OUT_DIR"), None);
        assert!(is_build_script("crates\\app\\build.rs") && !is_build_script("src/rebuild.rs"));
    }
}
