//! A conservative ECMAScript regular expression syntax check, for the errors that a pattern
//! written by hand commonly has. It accepts what it cannot judge: lookbehinds, group names,
//! property escapes and the unicode-mode rules for escapes are not checked.

use std::cmp::Ordering;

const VALID_FLAGS: &str = "dgimsuyv";
const LOOKBEHIND_PREFIX: usize = 3;
const LOOKAHEAD_PREFIX: usize = 2;
const BACKSPACE: char = '\u{8}';
const TRAILING_BACKSLASH: &str = "\\ at end of pattern";
const UNMATCHED: &str = "Unmatched ')'";
const UNTERMINATED_GROUP: &str = "Unterminated group";
const UNTERMINATED_CLASS: &str = "Unterminated character class";
const NOTHING_TO_REPEAT: &str = "Nothing to repeat";
const OUT_OF_ORDER_RANGE: &str = "Range out of order in character class";
const OUT_OF_ORDER_QUANTIFIER: &str = "numbers out of order in {} quantifier";

type Reason = Option<String>;

fn reason(text: &str) -> Reason {
    Some(text.to_owned())
}

/// The reason the pattern is invalid, or `None` when this check accepts it.
pub(super) fn problem(pattern: &str) -> Option<String> {
    let mut syntax = RegexSyntax {
        pattern: pattern.chars().collect(),
        index: 0,
    };
    let found = syntax.disjunction();
    if found.is_some() {
        return found;
    }
    (syntax.index < syntax.pattern.len()).then(|| UNMATCHED.to_owned())
}

/// The reason the flags are invalid, given the flags a caller allows beyond the valid ones.
pub(super) fn flag_problem(
    flags: &str,
    allowed: &std::collections::BTreeSet<String>,
) -> Option<String> {
    let mut seen = String::new();
    for flag in flags.chars() {
        if !VALID_FLAGS.contains(flag) && !allowed.contains(&flag.to_string()) {
            return Some(format!(
                "Invalid flags supplied to RegExp constructor '{flags}'"
            ));
        }
        if seen.contains(flag) {
            return Some(format!(
                "Duplicate flags ('{flag}') supplied to RegExp constructor"
            ));
        }
        seen.push(flag);
    }
    (flags.contains('u') && flags.contains('v'))
        .then(|| "Regex 'u' and 'v' flags cannot be used together".to_owned())
}

struct RegexSyntax {
    pattern: Vec<char>,
    index: usize,
}

impl RegexSyntax {
    fn at(&self, index: usize) -> Option<char> {
        self.pattern.get(index).copied()
    }

    fn current(&self) -> Option<char> {
        self.at(self.index)
    }

    fn starts_with(&self, prefix: &str) -> bool {
        prefix
            .chars()
            .enumerate()
            .all(|(offset, c)| self.at(self.index + offset) == Some(c))
    }

    /// Alternatives separated by a bar, up to the closing parenthesis of the enclosing group.
    fn disjunction(&mut self) -> Reason {
        let mut found = self.alternative();
        while found.is_none() && self.current() == Some('|') {
            self.index += 1;
            found = self.alternative();
        }
        found
    }

    /// Terms up to a bar, a closing parenthesis or the end.
    fn alternative(&mut self) -> Reason {
        while let Some(c) = self.current() {
            if c == '|' || c == ')' {
                return None;
            }
            let found = self.quantifiable();
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// An atom and its quantifier, or a quantifier that has nothing to repeat.
    fn quantifiable(&mut self) -> Reason {
        if self.current().is_some_and(is_quantifier_char) {
            return reason(NOTHING_TO_REPEAT);
        }
        let atom = self.atom();
        if atom.is_some() {
            atom
        } else {
            self.quantifier()
        }
    }

    fn atom(&mut self) -> Reason {
        match self.current() {
            Some('(') => self.group(),
            Some('[') => self.character_class(),
            Some('\\') => self.escape(),
            Some('{') if brace_end(&self.pattern, self.index).is_some() => {
                reason(NOTHING_TO_REPEAT)
            }
            _ => {
                self.index += 1;
                None
            }
        }
    }

    /// A quantifier after an atom, with its laziness mark.
    fn quantifier(&mut self) -> Reason {
        let c = self.current()?;
        let brace = if c == '{' {
            brace_end(&self.pattern, self.index)
        } else {
            None
        };
        if brace.is_none() && !is_quantifier_char(c) {
            return None;
        }
        if let Some(end) = brace {
            let body: String = self.pattern[self.index + 1..end - 1].iter().collect();
            if out_of_order(&body) {
                return reason(OUT_OF_ORDER_QUANTIFIER);
            }
            self.index = end;
        } else {
            self.index += 1;
        }
        if self.current() == Some('?') {
            self.index += 1;
        }
        None
    }
}

/// Escapes and groups.
impl RegexSyntax {
    fn escape(&mut self) -> Reason {
        if self.index + 1 >= self.pattern.len() {
            return reason(TRAILING_BACKSLASH);
        }
        self.index += 2;
        None
    }

    fn group(&mut self) -> Reason {
        self.index += 1;
        if self.current() == Some('?') {
            let prefix = self.group_prefix();
            if prefix.is_some() {
                return prefix;
            }
        }
        let inner = self.disjunction();
        if inner.is_some() {
            return inner;
        }
        if self.index >= self.pattern.len() {
            return reason(UNTERMINATED_GROUP);
        }
        self.index += 1;
        None
    }

    /// The prefix of a group that starts with a question mark; `None` when it is well formed.
    fn group_prefix(&mut self) -> Reason {
        if self.starts_with("?:") || self.starts_with("?=") || self.starts_with("?!") {
            self.index += LOOKAHEAD_PREFIX;
        } else if self.starts_with("?<=") || self.starts_with("?<!") {
            self.index += LOOKBEHIND_PREFIX;
        } else if self.starts_with("?<") {
            let close = (self.index..self.pattern.len()).find(|at| self.pattern[*at] == '>');
            let Some(close) = close else {
                return reason("Invalid capture group name");
            };
            self.index = close + 1;
        } else {
            return reason("Invalid group");
        }
        None
    }
}

/// Character classes.
impl RegexSyntax {
    /// The character class at the cursor: its characters, its ranges and its closing bracket.
    fn character_class(&mut self) -> Reason {
        self.index += 1;
        if self.current() == Some('^') {
            self.index += 1;
        }
        while self.current().is_some_and(|c| c != ']') {
            let Some(low) = self.class_atom() else {
                return reason(TRAILING_BACKSLASH);
            };
            let range = self.class_range(low);
            if range.is_some() {
                return range;
            }
        }
        if self.index >= self.pattern.len() {
            return reason(UNTERMINATED_CLASS);
        }
        self.index += 1;
        None
    }

    /// A range that starts at the low character: its high end must not be lower.
    fn class_range(&mut self, low: char) -> Reason {
        if self.index + 1 >= self.pattern.len()
            || self.current() != Some('-')
            || self.at(self.index + 1) == Some(']')
        {
            return None;
        }
        self.index += 1;
        let Some(high) = self.class_atom() else {
            return reason(TRAILING_BACKSLASH);
        };
        (low > high).then(|| OUT_OF_ORDER_RANGE.to_owned())
    }

    /// One character or escape inside a class, or `None` at a trailing backslash.
    fn class_atom(&mut self) -> Option<char> {
        let c = self.current()?;
        if c != '\\' {
            self.index += 1;
            return Some(c);
        }
        let escaped = self.at(self.index + 1)?;
        self.index += 2;
        Some(if escaped == 'b' { BACKSPACE } else { escaped })
    }
}

fn is_quantifier_char(c: char) -> bool {
    c == '*' || c == '+' || c == '?'
}

/// The index after a brace quantifier at `start`, or `None` when there is none.
fn brace_end(pattern: &[char], start: usize) -> Option<usize> {
    let mut at = digits_end(pattern, start + 1);
    if at == start + 1 || at >= pattern.len() {
        return None;
    }
    if pattern[at] == ',' {
        at = digits_end(pattern, at + 1);
    }
    (pattern.get(at) == Some(&'}')).then_some(at + 1)
}

fn digits_end(pattern: &[char], from: usize) -> usize {
    let mut at = from;
    while pattern.get(at).is_some_and(char::is_ascii_digit) {
        at += 1;
    }
    at
}

/// Whether a brace quantifier's lower bound is above its upper bound.
fn out_of_order(body: &str) -> bool {
    let bounds: Vec<&str> = body.split(',').collect();
    bounds.len() == 2 && !bounds[1].is_empty() && compare(bounds[0], bounds[1]) == Ordering::Greater
}

/// The order of two runs of decimal digits by their value.
fn compare(left: &str, right: &str) -> Ordering {
    let left = left.trim_start_matches('0');
    let right = right.trim_start_matches('0');
    left.len().cmp(&right.len()).then_with(|| left.cmp(right))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn patterns_written_by_hand_are_judged() {
        assert_eq!(problem("a(b|c)*"), None);
        assert_eq!(problem("[a-z]{2,3}?"), None);
        assert_eq!(problem("(?<name>x)(?<=y)"), None);
        assert_eq!(problem("a)").as_deref(), Some(UNMATCHED));
        assert_eq!(problem("(a").as_deref(), Some(UNTERMINATED_GROUP));
        assert_eq!(problem("[a").as_deref(), Some(UNTERMINATED_CLASS));
        assert_eq!(problem("*a").as_deref(), Some(NOTHING_TO_REPEAT));
        assert_eq!(problem("[z-a]").as_deref(), Some(OUT_OF_ORDER_RANGE));
        assert_eq!(problem("a{3,2}").as_deref(), Some(OUT_OF_ORDER_QUANTIFIER));
        assert_eq!(problem("a\\").as_deref(), Some(TRAILING_BACKSLASH));
        assert_eq!(problem("(?x)").as_deref(), Some("Invalid group"));
    }

    #[test]
    fn flags_are_judged() {
        let none = BTreeSet::new();
        assert_eq!(flag_problem("gi", &none), None);
        assert!(flag_problem("gg", &none).is_some_and(|text| text.starts_with("Duplicate")));
        assert!(flag_problem("z", &none).is_some_and(|text| text.starts_with("Invalid")));
        assert!(flag_problem("uv", &none).is_some());
        assert_eq!(flag_problem("z", &BTreeSet::from(["z".to_owned()])), None);
    }
}
