//! The names an f-string reads: the identifiers inside its `{...}` fields.

use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const OPEN: char = '{';
const CLOSE: char = '}';
const KEYWORDS: [&str; 14] = [
    "and", "or", "not", "in", "is", "if", "else", "for", "lambda", "None", "True", "False",
    "await", "yield",
];

/// `for <targets> in` of a comprehension inside a field. Java's `\s` and `\b` are ASCII.
static COMPREHENSION_TARGET: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r#"(?-u:\b)for[ \t\n\x0B\x0C\r]+([^'"]*?)[ \t\n\x0B\x0C\r]+in(?-u:\b)"#).ok()
});

/// A name read inside an f-string: the identifier and its character range in the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    /// The identifier.
    pub name: String,
    /// The index of its first character in the token text.
    pub from: usize,
    /// The index after its last character.
    pub to: usize,
}

/// Whether the token is an f-string: letters `f` and the string prefixes, then a quote.
#[must_use]
pub fn is_f_string(token: &str) -> bool {
    let prefix: Vec<char> = token
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    let quoted = token
        .chars()
        .nth(prefix.len())
        .is_some_and(|c| is_quote(&c));
    quoted
        && prefix.iter().all(|c| "rRbBuUfF".contains(*c))
        && prefix.iter().filter(|c| matches!(c, 'f' | 'F')).count() == 1
}

/// The names the fields of the f-string `token` read.
#[must_use]
pub fn names(token: &[char]) -> Vec<Use> {
    let mut uses = Vec::new();
    let mut index = 0;
    while index < token.len() {
        let doubled = token[index] == OPEN && token.get(index + 1) == Some(&OPEN);
        if doubled {
            index += 2;
        } else if token[index] == OPEN {
            index = field(token, index + 1, &mut uses);
        } else {
            index += 1;
        }
    }
    uses
}

fn field(token: &[char], start: usize, uses: &mut Vec<Use>) -> usize {
    let extent = extent(token, start);
    identifiers(token, start, extent.expression_end.min(extent.end), uses);
    if extent.expression_end < extent.end {
        nested_fields(token, extent.expression_end, extent.end, uses);
    }
    extent.next
}

/// Where a field starts its conversion or format spec, where it ends, and where the scan goes on.
struct Extent {
    expression_end: usize,
    end: usize,
    next: usize,
}

fn extent(token: &[char], start: usize) -> Extent {
    let mut depth: i32 = 1;
    let mut index = start;
    let mut expression_end = usize::MAX;
    while index < token.len() && depth > 0 {
        let current = token[index];
        if is_quote(&current) {
            index = skip_string(token, index);
            continue;
        }
        depth += depth_change(current);
        if depth == 1 && expression_end == usize::MAX && is_spec_start(token, start, index) {
            expression_end = index;
        }
        index += 1;
    }
    Extent {
        expression_end,
        end: index.saturating_sub(1),
        next: index,
    }
}

/// The character ranges of the expressions of the top-level fields of the f-string `token` that
/// carry the `!r` or `!a` conversion, which write the representation of the value: it escapes
/// line breaks and other control characters.
#[must_use]
pub fn represented(token: &[char]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut index = 0;
    while index < token.len() {
        let doubled = token[index] == OPEN && token.get(index + 1) == Some(&OPEN);
        if doubled {
            index += 2;
        } else if token[index] == OPEN {
            let extent = extent(token, index + 1);
            if is_representation(token, &extent) {
                found.push((index + 1, extent.expression_end));
            }
            index = extent.next;
        } else {
            index += 1;
        }
    }
    found
}

/// The character ranges of the conditions of the top-level fields of the f-string `token` that
/// are `'a' if <condition> else 'b'` with two string literals: the value is one of the two
/// literals whatever the condition reads.
#[must_use]
pub fn literal_choices(token: &[char]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut index = 0;
    while index < token.len() {
        let doubled = token[index] == OPEN && token.get(index + 1) == Some(&OPEN);
        if doubled {
            index += 2;
        } else if token[index] == OPEN {
            let extent = extent(token, index + 1);
            let end = extent.expression_end.min(extent.end);
            found.extend(choice(token, index + 1, end));
            index = extent.next;
        } else {
            index += 1;
        }
    }
    found
}

/// The range of the condition of `'a' if <condition> else 'b'` in `token[from..to]`.
fn choice(token: &[char], from: usize, to: usize) -> Option<(usize, usize)> {
    let skip_blanks = |mut at: usize| {
        while at < to && token[at].is_whitespace() {
            at += 1;
        }
        at
    };
    let first = skip_blanks(from);
    if !token.get(first).is_some_and(is_quote) {
        return None;
    }
    let keyword = skip_blanks(skip_string(token, first));
    let condition_start = keyword + 2;
    let is_if = token.get(keyword..condition_start) == Some(&['i', 'f'])
        && token.get(condition_start).is_some_and(|c| c.is_whitespace());
    if !is_if {
        return None;
    }
    let mut last = None;
    let mut index = condition_start;
    while index < to {
        if is_quote(&token[index]) {
            last = Some(index);
            index = skip_string(token, index);
        } else {
            index += 1;
        }
    }
    let literal = last?;
    let mut before = literal;
    while before > condition_start && token[before - 1].is_whitespace() {
        before -= 1;
    }
    let ends_there = skip_blanks(skip_string(token, literal)) == to;
    let else_word = before >= condition_start + 5
        && token[before - 4..before] == ['e', 'l', 's', 'e']
        && token[before - 5].is_whitespace();
    (ends_there && else_word).then_some((condition_start, before - 4))
}

fn is_representation(token: &[char], extent: &Extent) -> bool {
    let at = extent.expression_end;
    at < extent.end
        && token[at] == '!'
        && matches!(token.get(at + 1), Some('r' | 'a'))
        && (at + 2 == extent.end || token.get(at + 2) == Some(&':'))
}

pub const fn is_quote(current: &char) -> bool {
    matches!(current, '\'' | '"')
}

const fn depth_change(current: char) -> i32 {
    match current {
        OPEN => 1,
        CLOSE => -1,
        _ => 0,
    }
}

fn nested_fields(token: &[char], from: usize, to: usize, uses: &mut Vec<Use>) {
    let mut index = from;
    while index < to {
        index = if token[index] == OPEN {
            field(token, index + 1, uses)
        } else {
            index + 1
        };
    }
}

fn is_spec_start(token: &[char], start: usize, index: usize) -> bool {
    let current = token[index];
    let not_equal = current == '!' && token.get(index + 1) == Some(&'=');
    (current == ':' || current == '!') && !not_equal && bracket_depth(token, start, index) == 0
}

/// The open `(` and `[` between the start of the field and `end`.
fn bracket_depth(token: &[char], start: usize, end: usize) -> i32 {
    let mut depth = 0;
    for current in token.iter().take(end).skip(start) {
        depth += i32::from(matches!(current, '(' | '['));
        depth -= i32::from(matches!(current, ')' | ']'));
    }
    depth
}

pub fn skip_string(token: &[char], open: usize) -> usize {
    let quote = token[open];
    let mut index = open + 1;
    while index < token.len() && token[index] != quote {
        index += 1;
    }
    index + 1
}

/// Adds the identifiers of `token[from..to]` that are not keywords, attributes, quoted text or
/// comprehension targets.
fn identifiers(token: &[char], from: usize, to: usize, uses: &mut Vec<Use>) {
    let text = &token[from.min(token.len())..to.max(from).min(token.len())];
    let bound = comprehension_targets(text);
    let mut at = 0;
    while at < text.len() {
        if !is_start(text[at]) {
            at += 1;
            continue;
        }
        let begin = at;
        while at < text.len() && (is_start(text[at]) || text[at].is_ascii_digit()) {
            at += 1;
        }
        let name: String = text[begin..at].iter().collect();
        let keep = !is_quoted(text, begin)
            && !(begin > 0 && text[begin - 1] == '.')
            && !KEYWORDS.contains(&name.as_str())
            && !bound.contains(&name)
            && !is_keyword_argument(text, begin, at);
        if keep {
            uses.push(Use {
                name,
                from: from + begin,
                to: from + at,
            });
        }
    }
}

/// A name in a call's argument list that is followed by a single `=`, as in `f(maxsize=42)`.
fn is_keyword_argument(text: &[char], begin: usize, end: usize) -> bool {
    let before = text[..begin].iter().rev().find(|c| !c.is_whitespace());
    let mut after = text[end..].iter().filter(|c| !c.is_whitespace());
    let single_equals = after.next() == Some(&'=') && after.next() != Some(&'=');
    let open = text[..begin].iter().filter(|c| matches!(c, '(')).count();
    let closed = text[..begin].iter().filter(|c| matches!(c, ')')).count();
    single_equals && matches!(before, Some('(' | ',')) && open > closed
}

const fn is_start(current: char) -> bool {
    current.is_ascii_alphabetic() || current == '_'
}

fn comprehension_targets(text: &[char]) -> HashSet<String> {
    let joined: String = text.iter().collect();
    let mut bound = HashSet::new();
    let Some(pattern) = COMPREHENSION_TARGET.as_ref() else {
        return bound;
    };
    for captures in pattern.captures_iter(&joined) {
        let group: Vec<char> = captures[1].chars().collect();
        let mut names = Vec::new();
        identifiers_plain(&group, &mut names);
        bound.extend(names);
    }
    bound
}

/// Every identifier of `text`, with no filter.
fn identifiers_plain(text: &[char], out: &mut Vec<String>) {
    let mut at = 0;
    while at < text.len() {
        if !is_start(text[at]) {
            at += 1;
            continue;
        }
        let begin = at;
        while at < text.len() && (is_start(text[at]) || text[at].is_ascii_digit()) {
            at += 1;
        }
        out.push(text[begin..at].iter().collect());
    }
}

fn is_quoted(text: &[char], index: usize) -> bool {
    let mut inside = false;
    let mut quote = '\0';
    for current in text.iter().take(index) {
        if inside && *current == quote {
            inside = false;
        } else if !inside && is_quote(current) {
            inside = true;
            quote = *current;
        }
    }
    inside
}
