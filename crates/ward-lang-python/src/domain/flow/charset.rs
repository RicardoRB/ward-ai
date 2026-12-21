//! Regular expressions that match only text with no path separator and no dot, and the names a
//! file compiles them to: a value that passes `fullmatch` of one cannot name another folder.

use crate::domain::syntax::{ASSIGNMENT_PARTS, TRIPLE_QUOTE_LEN};
use super::super::syntax::{leaves, words};
use super::imports::Aliases;
use super::literals::bindings;
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The length of the `(?:` that opens a non-capturing group.
const NON_CAPTURING_PREFIX_LEN: usize = 3;
/// The members of a range written in a class: the first character, the dash and the last.
const RANGE_PARTS: usize = 3;
/// The tokens of `re.compile(`: the module, a dot, the function and the parenthesis.
const RE_COMPILE_TOKENS: usize = 4;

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
    let width = if literal.starts_with("\"\"\"") || literal.starts_with("'''") { TRIPLE_QUOTE_LEN } else { 1 };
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
                if group && chars.get(at + 2..at + NON_CAPTURING_PREFIX_LEN) != Some(&[':']) {
                    return false;
                }
                at += if group { TRIPLE_QUOTE_LEN } else { 1 };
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
    members.windows(RANGE_PARTS).all(|window| match window {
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
        .filter(|statement| statement.kind == "expr_stmt" && statement.children.len() == ASSIGNMENT_PARTS)
        .filter_map(|statement| {
            let target = words(&statement.children[0]);
            let value = words(&statement.children[2]);
            let call = re_module && value.len() > RE_COMPILE_TOKENS + 1 && value[..RE_COMPILE_TOKENS] == ["re", ".", "compile", "("];
            let named = target.len() == 1 && counts.get(&target[0]) == Some(&1);
            (call && named && is_plain_pattern(&value[4]) && matches!(value[5].as_str(), ")" | ","))
                .then(|| target[0].clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_needs_a_quote_and_only_string_prefixes_that_keep_the_text() {
        assert!(is_plain_pattern("\"abc\""));
        assert!(is_plain_pattern("u'abc'"));
        assert!(is_plain_pattern("Ur\"abc\""));
        assert!(!is_plain_pattern("abc"));
        assert!(!is_plain_pattern("f\"abc\""));
        assert!(!is_plain_pattern("b\"abc\""));
    }

    #[test]
    fn a_triple_quoted_pattern_is_read_without_its_quotes_and_an_empty_one_is_no_pattern() {
        assert!(is_plain_pattern("'''abc'''"));
        assert!(is_plain_pattern("\"\"\"abc\"\"\""));
        assert!(!is_plain_pattern("\"\"\"\"\"\""));
        assert!(!is_plain_pattern("''''''"));
        assert!(!is_plain_pattern("\"\""));
        assert!(!is_plain_pattern("\"\"\"a.b\"\"\""));
    }

    #[test]
    fn a_dot_or_a_slash_outside_a_set_names_a_separator() {
        assert!(!is_plain_pattern("\"a.b\""));
        assert!(!is_plain_pattern("\"a/b\""));
        assert!(is_plain_pattern("\"a+b*\""));
    }

    #[test]
    fn a_backslash_is_a_separator_unless_a_raw_pattern_writes_a_digit_or_word_class() {
        assert!(!is_plain_pattern("\"\\d+\""));
        assert!(!is_plain_pattern("\"a\\wb\""));
        assert!(is_plain_pattern("r\"\\d+\""));
        assert!(is_plain_pattern("R'a\\wb'"));
        assert!(!is_plain_pattern("r\"\\.\""));
        assert!(!is_plain_pattern("r\"a\\\\b\""));
        assert!(!is_plain_pattern("r\"\\"));
    }

    #[test]
    fn a_group_must_be_plain_or_non_capturing() {
        assert!(is_plain_pattern("\"(abc)\""));
        assert!(is_plain_pattern("\"(a)(b)\""));
        assert!(is_plain_pattern("\"(?:abc)\""));
        assert!(is_plain_pattern("\"ab(?:c)d\""));
        assert!(is_plain_pattern("\"abc(d)\""));
        assert!(!is_plain_pattern("\"(?P<name>abc)\""));
        assert!(!is_plain_pattern("\"ab(?P<name>c)\""));
        assert!(!is_plain_pattern("\"(?=abc)\""));
        assert!(!is_plain_pattern("\"(?\""));
    }

    #[test]
    fn a_set_of_plain_members_is_plain_and_one_with_a_separator_is_not() {
        assert!(is_plain_pattern("\"[a-z]+\""));
        assert!(is_plain_pattern("\"ab[cd]e\""));
        assert!(is_plain_pattern("\"[]a]\""));
        assert!(is_plain_pattern("\"[[]\""));
        assert!(!is_plain_pattern("\"[a.]\""));
        assert!(!is_plain_pattern("\"[a/]\""));
        assert!(!is_plain_pattern("\"[a\\]\""));
        assert!(!is_plain_pattern("\"[^a]\""));
        assert!(!is_plain_pattern("\"[abc\""));
        assert!(!is_plain_pattern("\"[\""));
    }

    #[test]
    fn a_range_that_spans_a_separator_is_no_plain_set() {
        assert!(is_plain_pattern("\"[a-z0-9_-]\""));
        assert!(is_plain_pattern("\"[-a]\""));
        assert!(!is_plain_pattern("\"[+-0]\""));
        assert!(!is_plain_pattern("\"[ -~]\""));
        assert!(!is_plain_pattern("\"[--/]\""));
        assert!(!is_plain_pattern("\"[.-a]\""));
    }

    #[test]
    fn a_raw_set_may_hold_a_class_shorthand_or_an_escaped_dash_and_a_plain_one_may_not() {
        assert!(is_plain_pattern("r\"[\\d]\""));
        assert!(is_plain_pattern("r\"ab[\\w_]\""));
        assert!(is_plain_pattern("r\"[\\-]\""));
        assert!(is_plain_pattern("r\"ab[\\-]\""));
        assert!(!is_plain_pattern("\"[\\d]\""));
        assert!(!is_plain_pattern("\"[\\-]\""));
        assert!(!is_plain_pattern("r\"[\\.]\""));
        assert!(!is_plain_pattern("r\"ab[\\d/]\""));
        assert!(!is_plain_pattern("r\"ab[\\-/]\""));
        assert!(!is_plain_pattern("r\"[\\d.]\""));
    }
}
