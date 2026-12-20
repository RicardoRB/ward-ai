//! Calls that strip every line break from a string: `replace` and `replaceAll` chains.

use ward_analysis_engine::domain::regex::Builtin;
use std::sync::LazyLock;
use ward_analysis_engine::domain::regex::JavaRegex;

/// The groups of `TRAILING`: the method, the target and the replacement.
const NAME_GROUP: usize = 1;
const TARGET_GROUP: usize = 2;
const REPLACEMENT_GROUP: usize = 3;

pub(super) const NAME: &str = "<line-breaks-removed>";
const STRING_TYPE: &str = "java.lang.String";
const LITERAL: &str = r#"("(?:[^"\\]|\\.)*+"|'(?:[^'\\]|\\.)++')"#;
const BREAKS: [char; 2] = ['\r', '\n'];
const ESCAPES: [(char, char); 9] = [
    ('n', '\n'),
    ('r', '\r'),
    ('t', '\t'),
    ('b', '\u{8}'),
    ('f', '\u{c}'),
    ('s', ' '),
    ('"', '"'),
    ('\'', '\''),
    ('\\', '\\'),
];

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

static WHOLE_LITERAL: LazyLock<Builtin> = LazyLock::new(|| regex(&format!("^{LITERAL}$")));
static QUOTED: LazyLock<Builtin> = LazyLock::new(|| regex(LITERAL));
static FACTORY: LazyLock<Builtin> = LazyLock::new(|| {
    regex(
        r"^(?:(?:java\.lang\.)?String\.(?:valueOf|format|join)|(?:java\.util\.)?Objects\.toString)\(",
    )
});
static TRAILING: LazyLock<Builtin> =
    LazyLock::new(|| regex(&format!(r"\.(replace|replaceAll)\({LITERAL},{LITERAL}\)$")));

fn is_replace(name: &str) -> bool {
    name == "replace" || name == "replaceAll"
}

fn value(literal: &str) -> Option<String> {
    if !WHOLE_LITERAL.is_whole_match(literal) {
        return None;
    }
    let chars: Vec<char> = literal.chars().collect();
    let body = &chars[1..chars.len() - 1];
    let mut text = String::new();
    let mut at = 0;
    while at < body.len() {
        if body[at] != '\\' {
            text.push(body[at]);
            at += 1;
            continue;
        }
        let code = *body.get(at + 1)?;
        let (_, decoded) = ESCAPES.iter().find(|(key, _)| *key == code)?;
        text.push(*decoded);
        at += 2;
    }
    Some(text)
}

fn safe_replacement(name: &str, replacement: &str) -> bool {
    let line_break = replacement.contains(['\r', '\n']);
    let special = replacement.contains(['$', '\\']);
    !line_break && !(name == "replaceAll" && special)
}

fn removed_by(name: &str, target: &str, replacement: &str) -> Vec<char> {
    let (Some(from), Some(to)) = (value(target), value(replacement)) else {
        return Vec::new();
    };
    if !safe_replacement(name, &to) {
        return Vec::new();
    }
    if name == "replace" {
        return BREAKS
            .into_iter()
            .filter(|b| b.to_string() == from)
            .collect();
    }
    let Ok(pattern) = JavaRegex::new(&from) else {
        return Vec::new();
    };
    BREAKS
        .into_iter()
        .filter(|b| pattern.is_whole_match(&b.to_string()))
        .collect()
}

fn closes_at_end(text: &str, open: usize) -> bool {
    let code = quoted_removed(&QUOTED, text);
    let chars: Vec<char> = code.chars().collect();
    let mut depth = 0_i32;
    for next in &chars[open..chars.len().saturating_sub(1)] {
        depth += match next {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        if depth == 0 {
            return false;
        }
    }
    code.ends_with(')')
}

fn quoted_removed(quoted: &Builtin, text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut kept = String::new();
    let mut from = 0;
    for (start, end) in quoted.find_all(text) {
        kept.extend(&chars[from..start]);
        from = end;
    }
    kept.extend(&chars[from..]);
    kept
}

fn is_string_expression(text: &str) -> bool {
    if text.ends_with(".toString()") {
        return true;
    }
    FACTORY
        .captures(text)
        .and_then(|found| found.range(0))
        .is_some_and(|(_, end)| closes_at_end(text, end - 1))
}

/// Whether the call and the calls chained before it remove both `\r` and `\n` from a string.
pub(super) fn removes_all(
    name: &str,
    arguments: &[String],
    qualifier: &str,
    types: &dyn Fn(&str) -> Option<String>,
) -> bool {
    if arguments.len() != 2 || !is_replace(name) {
        return false;
    }
    let mut removed = removed_by(name, &arguments[0], &arguments[1]);
    let mut base = qualifier.to_owned();
    while let Some(found) = TRAILING.captures(&base) {
        removed.extend(removed_by(found.text(NAME_GROUP), found.text(TARGET_GROUP), found.text(REPLACEMENT_GROUP)));
        let start = found.range(0).map_or(0, |(start, _)| start);
        base = base.chars().take(start).collect();
    }
    let string = types(&base).is_some_and(|t| t == STRING_TYPE) || is_string_expression(&base);
    string && BREAKS.iter().all(|b| removed.contains(b))
}
