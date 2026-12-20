//! Regular expressions that match only text with no path separator and no dot, and the names a
//! file compiles them to: a value that passes `fullmatch` of one cannot name another folder.

use super::super::syntax::{leaves, words};
use super::imports::Aliases;
use super::literals::bindings;
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The code points that a character set must not admit: `.`, `/` and `\`.
const SEPARATORS: [char; 3] = ['.', '/', '\\'];

/// Whether `token` is a plain string literal holding a regular expression that no text with a
/// separator, a dot or a backslash can match in full.
#[must_use]
pub fn is_plain_pattern(token: &str) -> bool {
    let Some(quote) = token.find(['"', '\'']) else {
        return false;
    };
    let prefix = &token[..quote];
    if !prefix.chars().all(|c| matches!(c, 'r' | 'R' | 'u' | 'U')) {
        return false;
    }
    let raw = prefix.contains(['r', 'R']);
    let literal = &token[quote..];
    let width = if literal.starts_with("\"\"\"") || literal.starts_with("'''") { 3 } else { 1 };
    let Some(body) = literal.get(width..literal.len().saturating_sub(width)) else {
        return false;
    };
    let chars: Vec<char> = body.chars().collect();
    !chars.is_empty() && plain(&chars, raw)
}

fn plain(chars: &[char], raw: bool) -> bool {
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '.' | '/' => return false,
            '\\' if !raw => return false,
            '\\' => {
                if !matches!(chars.get(at + 1), Some('d' | 'w')) {
                    return false;
                }
                at += 2;
            }
            '[' => {
                let Some(next) = class(chars, at + 1, raw) else {
                    return false;
                };
                at = next;
            }
            '(' => {
                let group = chars.get(at + 1) == Some(&'?');
                if group && chars.get(at + 2..at + 3) != Some(&[':']) {
                    return false;
                }
                at += if group { 3 } else { 1 };
            }
            _ => at += 1,
        }
    }
    true
}

/// A member of a character set.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Member {
    Char(char),
    /// An unescaped `-`: a range when a character is on both sides.
    Dash,
    /// `\d` or `\w`.
    Shorthand,
}

/// The index after the character set that starts at `from` (just after the `[`), or none when it
/// is negated, unterminated or admits a separator.
fn class(chars: &[char], from: usize, raw: bool) -> Option<usize> {
    let mut at = from;
    if chars.get(at) == Some(&'^') {
        return None;
    }
    let mut members = Vec::new();
    while at < chars.len() && (chars[at] != ']' || at == from) {
        match chars[at] {
            '\\' if raw && matches!(chars.get(at + 1), Some('d' | 'w')) => {
                members.push(Member::Shorthand);
                at += 2;
            }
            '\\' if raw && chars.get(at + 1) == Some(&'-') => {
                members.push(Member::Char('-'));
                at += 2;
            }
            '\\' | '.' | '/' => return None,
            '-' => {
                members.push(Member::Dash);
                at += 1;
            }
            other => {
                members.push(Member::Char(other));
                at += 1;
            }
        }
    }
    (chars.get(at) == Some(&']') && ranges_ok(&members)).then_some(at + 1)
}

/// Whether no `a-b` range of the set holds a separator.
fn ranges_ok(members: &[Member]) -> bool {
    members.windows(3).all(|window| match window {
        [Member::Char(low), Member::Dash, Member::Char(high)] => {
            !SEPARATORS.iter().any(|sep| low <= sep && sep <= high)
        }
        _ => true,
    })
}

/// The names of the top-level `NAME = re.compile("<plain pattern>", ...)` statements, for a name
/// that is bound once.
#[must_use]
pub fn compiled(tree: &SyntaxNode, imports: &Aliases) -> HashSet<String> {
    let counts = bindings(tree);
    let re_module = imports.get("re").is_some_and(|module| module == "re");
    leaves(tree)
        .into_iter()
        .filter(|statement| statement.kind == "expr_stmt" && statement.children.len() == 3)
        .filter_map(|statement| {
            let target = words(&statement.children[0]);
            let value = words(&statement.children[2]);
            let call = re_module && value.len() > 5 && value[..4] == ["re", ".", "compile", "("];
            let named = target.len() == 1 && counts.get(&target[0]) == Some(&1);
            (call && named && is_plain_pattern(&value[4]) && matches!(value[5].as_str(), ")" | ","))
                .then(|| target[0].clone())
        })
        .collect()
}
