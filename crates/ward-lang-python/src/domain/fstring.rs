//! The names an f-string reads: the identifiers inside its `{...}` fields.

use crate::domain::syntax::TRIPLE_QUOTE_LEN;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

/// The keyword that separates the value from the alternative of a conditional expression.
const ELSE_WORD: [char; 4] = ['e', 'l', 's', 'e'];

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
    names_in(token, 0, token.len(), &HashSet::new(), &mut uses);
    uses.sort_by_key(|used| used.from);
    uses
}

/// The names the fields of `token[from..to]` read; `bound` holds the comprehension targets of the
/// enclosing fields. Indices stay relative to the whole token, so a nested f-string reports the
/// place of a name in the outermost token.
fn names_in(token: &[char], from: usize, to: usize, bound: &HashSet<String>, uses: &mut Vec<Use>) {
    let mut index = from;
    while index < to {
        let doubled = token[index] == OPEN && token.get(index + 1) == Some(&OPEN);
        if doubled {
            index += 2;
        } else if token[index] == OPEN {
            index = field(token, index + 1, bound, uses);
        } else {
            index += 1;
        }
    }
}

fn field(token: &[char], start: usize, bound: &HashSet<String>, uses: &mut Vec<Use>) -> usize {
    let extent = extent(token, start);
    identifiers(token, start, extent.expression_end.min(extent.end), bound, uses);
    if extent.expression_end < extent.end {
        nested_fields(token, extent.expression_end, extent.end, bound, uses);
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
    let else_word = before >= condition_start + ELSE_WORD.len() + 1
        && token[before - ELSE_WORD.len()..before] == ELSE_WORD
        && token[before - (ELSE_WORD.len() + 1)].is_whitespace();
    (ends_there && else_word).then_some((condition_start, before - ELSE_WORD.len()))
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

fn nested_fields(
    token: &[char],
    from: usize,
    to: usize,
    bound: &HashSet<String>,
    uses: &mut Vec<Use>,
) {
    let mut index = from;
    while index < to {
        index = if token[index] == OPEN {
            field(token, index + 1, bound, uses)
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

/// The index after the string literal whose opening quote is `token[open]`: a triple-quoted
/// literal ends at its closing triple, and a backslash keeps the next character in the literal.
pub fn skip_string(token: &[char], open: usize) -> usize {
    let quote = token[open];
    let triple = token.get(open + 1) == Some(&quote) && token.get(open + 2) == Some(&quote);
    let mut index = open + if triple { TRIPLE_QUOTE_LEN } else { 1 };
    while index < token.len() {
        index += match token[index] {
            '\\' => 2,
            current if current != quote => 1,
            _ if !triple => return index + 1,
            _ if closes_triple(token, index) => return index + TRIPLE_QUOTE_LEN,
            _ => 1,
        };
    }
    token.len()
}

/// Whether the three characters at `index` are the quote that closes a triple-quoted literal.
fn closes_triple(token: &[char], index: usize) -> bool {
    let quote = token[index];
    token.get(index + 1) == Some(&quote) && token.get(index + 2) == Some(&quote)
}

/// A piece of a field expression that is not a name: a string literal, with its prefix, or a
/// number.
struct Literal {
    /// The index of its first character, the prefix included.
    from: usize,
    /// The index after its last character.
    to: usize,
    /// Whether it is an f-string, whose own fields read names.
    formatted: bool,
}

/// The string prefix (up to two letters of `rRbBuUfF`) that ends right before the quote at `quote`,
/// or `None` when the word before the quote is a name.
fn prefix_before(token: &[char], from: usize, quote: usize) -> Option<usize> {
    let mut begin = quote;
    while begin > from && is_word(token[begin - 1]) {
        begin -= 1;
    }
    let word = &token[begin..quote];
    let valid = word.len() <= 2 && word.iter().all(|c| "rRbBuUfF".contains(*c));
    valid.then_some(begin)
}

/// The string and number literals of `token[from..to]`, in order.
fn literals(token: &[char], from: usize, to: usize) -> Vec<Literal> {
    let mut found = Vec::new();
    let mut at = from;
    while at < to {
        let current = token[at];
        if is_quote(&current) {
            let begin = prefix_before(token, from, at).map_or(at, |b| b.max(from));
            let formatted = token[begin..at].iter().any(|c| matches!(c, 'f' | 'F'));
            let end = skip_string(token, at).min(to);
            found.push(Literal {
                from: begin,
                to: end,
                formatted,
            });
            at = end;
        } else if current.is_ascii_digit() && !(at > from && is_word(token[at - 1])) {
            let begin = at;
            while at < to && (is_word(token[at]) || number_dot(token, at, to)) {
                at += 1;
            }
            found.push(Literal {
                from: begin,
                to: at,
                formatted: false,
            });
        } else {
            at += 1;
        }
    }
    found
}

/// Whether `token[at]` is a `.` that belongs to a number such as `1.5`, and not an attribute.
fn number_dot(token: &[char], at: usize, to: usize) -> bool {
    token[at] == '.' && at + 1 < to && token[at + 1].is_ascii_digit()
}

const fn is_word(current: char) -> bool {
    is_start(current) || current.is_ascii_digit()
}

/// The text of `token[from..to]` with its literals (and the prefix of each) blanked out, so that
/// the quotes, keywords and brackets of a string never take part in the checks of a name.
fn masked(token: &[char], from: usize, to: usize, found: &[Literal]) -> Vec<char> {
    let mut text: Vec<char> = token[from..to].to_vec();
    for literal in found {
        for index in literal.from.max(from)..literal.to.min(to) {
            text[index - from] = ' ';
        }
    }
    text
}

/// Adds the identifiers of `token[from..to]` that are not keywords, attributes, literals or
/// comprehension targets, and the names the nested f-strings of the field read.
fn identifiers(
    token: &[char],
    from: usize,
    to: usize,
    enclosing: &HashSet<String>,
    uses: &mut Vec<Use>,
) {
    let to = to.max(from).min(token.len());
    let from = from.min(to);
    let found = literals(token, from, to);
    let text = masked(token, from, to, &found);
    let mut bound = comprehension_targets(&text);
    bound.extend(enclosing.iter().cloned());
    let mut at = 0;
    while at < text.len() {
        if !is_start(text[at]) {
            at += 1;
            continue;
        }
        let begin = at;
        while at < text.len() && is_word(text[at]) {
            at += 1;
        }
        let name: String = text[begin..at].iter().collect();
        let keep = !(begin > 0 && text[begin - 1] == '.')
            && !KEYWORDS.contains(&name.as_str())
            && !bound.contains(&name)
            && !is_keyword_argument(&text, begin, at);
        if keep {
            uses.push(Use {
                name,
                from: from + begin,
                to: from + at,
            });
        }
    }
    for literal in found.iter().filter(|literal| literal.formatted) {
        names_in(token, literal.from, literal.to, &bound, uses);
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
        while at < text.len() && is_word(text[at]) {
            at += 1;
        }
        out.push(text[begin..at].iter().collect());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(token: &str) -> Vec<(String, usize)> {
        let chars: Vec<char> = token.chars().collect();
        names(&chars)
            .into_iter()
            .map(|used| (used.name, used.from))
            .collect()
    }

    fn only(token: &str) -> Vec<String> {
        read(token).into_iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn a_prefixed_literal_in_a_field_is_one_string() {
        assert_eq!(only(r#"f"={x.rstrip(b'=').decode()}""#), ["x"]);
        assert_eq!(only(r#"f'{x.rstrip(rb"=")}{y.strip(r"x")}'"#), ["x", "y"]);
        assert_eq!(only(r#"f"{x.join(B'a', Rb'b', u'c')}""#), ["x"]);
    }

    #[test]
    fn a_name_that_ends_in_a_prefix_letter_is_still_a_name() {
        assert_eq!(only(r#"f"{ab}{f(sub)}{b}""#), ["ab", "f", "sub", "b"]);
    }

    #[test]
    fn an_underscored_number_reads_no_name() {
        assert_eq!(only(r#"f"{n / 1_000_000:.1f}M""#), ["n"]);
        assert_eq!(only(r#"f"{0x_FF + 1e1_0 + 1_0.5_0j + n}""#), ["n"]);
    }

    #[test]
    fn a_nested_f_string_reads_its_own_fields_at_their_place_in_the_outer_token() {
        let token = r#"f"{str(f'{key}={value}')}""#;
        assert_eq!(only(token), ["str", "key", "value"]);
        let chars: Vec<char> = token.chars().collect();
        for used in names(&chars) {
            let text: String = chars[used.from..used.to].iter().collect();
            assert_eq!(text, used.name);
        }
    }

    #[test]
    fn a_nested_f_string_of_the_same_quote_reads_its_fields() {
        assert_eq!(only(r#"f"{f"{a}" + b}""#), ["a", "b"]);
    }

    #[test]
    fn a_triple_quoted_f_string_in_a_field_ignores_its_text() {
        let token = r#"f"""<div>{"".join(f'''<span class="{c}">{t}</span>''' for c, t in rows)}</div>""""#;
        assert_eq!(only(token), ["rows"]);
    }

    #[test]
    fn a_triple_quoted_plain_string_in_a_field_reads_no_name() {
        assert_eq!(only(r#"f"{x + '''a } b'''}""#), ["x"]);
    }

    #[test]
    fn a_real_name_beside_the_literals_is_still_read() {
        assert_eq!(only(r#"f"{b'=' + missing}""#), ["missing"]);
        assert_eq!(only(r#"f"{str(f'{missing}')}""#), ["str", "missing"]);
    }

    #[test]
    fn a_bracket_in_a_string_does_not_open_the_format_spec() {
        assert_eq!(only(r#"f"{d[':']:>{width}}""#), ["d", "width"]);
    }
}
