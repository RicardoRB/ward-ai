//! Calls inside the fields of an f-string.

use super::super::fstring::{is_quote, names, skip_string};

/// A call in an f-string: the callee as written, where it is, and its arguments.
pub struct FCall {
    pub callee: String,
    pub from: usize,
    pub to: usize,
    pub arguments: Vec<(usize, usize)>,
}

/// The calls of an f-string token whose callee is a name read in a field.
#[must_use]
pub fn calls(token: &[char]) -> Vec<FCall> {
    let mut found = Vec::new();
    for used in names(token) {
        let end = attribute_end(token, used.to);
        if token.get(end) == Some(&'(') {
            found.push(FCall {
                callee: token[used.from..end].iter().collect(),
                from: used.from,
                to: end,
                arguments: arguments(token, end),
            });
        }
    }
    found
}

fn attribute_end(token: &[char], start: usize) -> usize {
    let mut end = start;
    while token.get(end) == Some(&'.')
        && token
            .get(end + 1)
            .is_some_and(|c| c.is_ascii_alphabetic() || *c == '_')
    {
        end += 2;
        while token
            .get(end)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
        {
            end += 1;
        }
    }
    end
}

fn arguments(token: &[char], open: usize) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut depth = 0_i32;
    let mut from = open + 1;
    let mut index = open;
    while index < token.len() {
        let current = token[index];
        if is_quote(&current) {
            index = skip_string(token, index);
            continue;
        }
        depth += i32::from("([{".contains(current));
        depth -= i32::from(")]}".contains(current));
        if depth == 0 || depth == 1 && current == ',' {
            add_argument(token, from, index, &mut found);
            from = index + 1;
        }
        if depth == 0 {
            return found;
        }
        index += 1;
    }
    Vec::new()
}

fn add_argument(token: &[char], from: usize, to: usize, found: &mut Vec<(usize, usize)>) {
    let blank = token[from.min(to)..to].iter().all(|c| java_whitespace(*c));
    if !blank {
        found.push((from, to));
    }
}

/// `Character.isWhitespace`: Unicode spaces except the no-break ones, plus the ASCII separators.
fn java_whitespace(c: char) -> bool {
    matches!(c, '\u{1c}'..='\u{1f}')
        || c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}')
}
