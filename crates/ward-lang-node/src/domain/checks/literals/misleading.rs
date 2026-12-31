//! The check of regular expression character classes that match differently than they look.

use super::{last_index, leaf_text, nodes_of, shifted};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const REGEX: &str = "RegularExpressionLiteral";
const HEX_RADIX: u32 = 16;
const BRACED_START: usize = 3;
const ESCAPE_WIDTH: usize = 2;
const SHORT_HEX: usize = 4;
const REGIONAL: (u32, u32) = (0x1F1E6, 0x1F1FF);
const EMOJI_FIRST: u32 = 0x1F000;
const MODIFIER: (u32, u32) = (0x1F3FB, 0x1F3FF);
const COMBINING: (u32, u32) = (0x0300, 0x036F);
const HIGH_SURROGATE: (u32, u32) = (0xD800, 0xDBFF);
const LOW_SURROGATE: (u32, u32) = (0xDC00, 0xDFFF);

/// Reports a regular expression character class that matches differently than it looks, like
/// ESLint `no-misleading-character-class`: a surrogate pair without the `u` flag, a combining
/// mark after another character, a pair of regional indicators, or a modifier after an emoji.
/// The check reads the literals; the `RegExp` constructor is not read.
#[derive(Debug, Clone)]
pub struct MisleadingCharacterClassCheck {
    message: String,
}

impl MisleadingCharacterClassCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for MisleadingCharacterClassCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        nodes_of(root, &[REGEX])
            .into_iter()
            .filter_map(|node| {
                let at = literal_misleading(node)?;
                Some(RuleMatch::at(
                    shifted(node.span, at + 1)?,
                    self.message.clone(),
                ))
            })
            .collect()
    }
}

/// The index in the literal's pattern of a misleading sequence, read from its source.
fn literal_misleading(node: &SyntaxNode) -> Option<usize> {
    let literal: Vec<char> = leaf_text(node).chars().collect();
    let end = last_index(&literal, '/').filter(|end| *end > 0)?;
    let flags = &literal[end + 1..];
    let mut pattern = literal[1..end].to_vec();
    if flags.contains(&'v') {
        blank_strings(&mut pattern);
    }
    misleading(&pattern, flags.contains(&'u') || flags.contains(&'v'))
}

/// Replaces each `\q{...}` of the `v` flag, which matches its strings whole, with spaces of the
/// same length, so that what stands around it keeps its place.
fn blank_strings(pattern: &mut [char]) {
    let mut index = 0;
    while index + 2 < pattern.len() {
        if pattern[index] != '\\' {
            index += 1;
            continue;
        }
        if pattern[index + 1] == 'q' && pattern[index + 2] == '{' {
            let close = (index + BRACED_START..pattern.len()).find(|at| pattern[*at] == '}' && pattern[at - 1] != '\\');
            let end = close.map_or(pattern.len(), |close| close + 1);
            pattern[index..end].fill(' ');
            index = end;
        } else {
            index += ESCAPE_WIDTH;
        }
    }
}

/// The index in the pattern of the first character of a misleading sequence, if there is one.
fn misleading(pattern: &[char], unicode: bool) -> Option<usize> {
    let mut index = 0;
    while index < pattern.len() {
        if pattern[index] == '[' {
            let close = class_end(pattern, index);
            let body = pattern.get(index + 1..close).unwrap_or(&[]);
            if let Some(inner) = class_misleading(body, unicode) {
                return Some(index + 1 + inner);
            }
            index = close + 1;
        } else {
            index += if pattern[index] == '\\' {
                ESCAPE_WIDTH
            } else {
                1
            };
        }
    }
    None
}

/// The index of the bracket that closes a class, or the end of the pattern.
fn class_end(pattern: &[char], open: usize) -> usize {
    let mut index = open + 1;
    while index < pattern.len() && pattern[index] != ']' {
        index += if pattern[index] == '\\' { 2 } else { 1 };
    }
    index.min(pattern.len() - 1)
}

/// One character of a class body: its code point, its start and whether it came from a `\u`
/// escape.
#[derive(Debug, Clone, Copy)]
struct Point {
    value: u32,
    start: usize,
    escaped: bool,
}

/// The start of the first character of a misleading sequence in a class body, if there is one.
fn class_misleading(body: &[char], unicode: bool) -> Option<usize> {
    let mut points = Vec::new();
    let mut index = 0;
    while index < body.len() {
        let (value, next, escaped) = read_code_point(body, index);
        points.push(Point {
            value,
            start: index,
            escaped,
        });
        index = next;
    }
    if !unicode && let Some(pair) = surrogate_escapes(&points) {
        return Some(pair.start);
    }
    points
        .windows(2)
        .find(|pair| {
            unicode && adjacent_flags(pair[0].value, pair[1].value)
                || combines_with_base(pair[0], pair[1])
        })
        .map(|pair| pair[0].start)
}

/// A high and a low surrogate, each written as an escape, next to each other in a class.
fn surrogate_escapes(points: &[Point]) -> Option<Point> {
    points
        .windows(2)
        .find(|pair| {
            pair[0].escaped
                && pair[1].escaped
                && in_range(pair[0].value & 0xFFFF, HIGH_SURROGATE)
                && in_range(pair[1].value & 0xFFFF, LOW_SURROGATE)
        })
        .map(|pair| pair[0])
}

/// A combining mark right after a base character; a mark after another mark, or after the `-` of
/// a range (`[\u0300-\u036f]`), is not a base and a mark.
fn combines_with_base(previous: Point, current: Point) -> bool {
    in_range(current.value, COMBINING)
        && !in_range(previous.value, COMBINING)
        && (previous.escaped || previous.value != u32::from('-'))
}

fn adjacent_flags(previous: u32, current: u32) -> bool {
    let regional = in_range(previous, REGIONAL) && in_range(current, REGIONAL);
    let modified = in_range(current, MODIFIER) && previous >= EMOJI_FIRST;
    regional || modified
}

fn in_range(point: u32, (first, last): (u32, u32)) -> bool {
    (first..=last).contains(&point)
}

/// The code point at an index of a class body, the index after it, and whether it came from a
/// `\uXXXX` or `\u{...}` escape; another escape stands for its character.
fn read_code_point(body: &[char], index: usize) -> (u32, usize, bool) {
    if body[index] != '\\' || index + 1 >= body.len() {
        return (u32::from(body[index]), index + 1, false);
    }
    let kind = body[index + 1];
    if kind == 'u'
        && body.get(index + 2) == Some(&'{')
        && let Some(read) = braced(body, index)
    {
        return read;
    }
    if kind == 'u'
        && index + 2 + SHORT_HEX <= body.len()
        && let Some(value) = hex(&body[index + 2..index + 2 + SHORT_HEX])
    {
        return (value, index + 2 + SHORT_HEX, true);
    }
    (u32::from(kind), index + 2, false)
}

/// The code point of a `\u{...}` escape at an index, with the index after it.
fn braced(body: &[char], index: usize) -> Option<(u32, usize, bool)> {
    let close = (index + BRACED_START..body.len()).find(|at| body[*at] == '}')?;
    let value = hex(&body[index + BRACED_START..close])?;
    Some((value, close + 1, true))
}

fn hex(digits: &[char]) -> Option<u32> {
    let text: String = digits.iter().collect();
    u32::from_str_radix(&text, HEX_RADIX).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(pattern: &str, unicode: bool) -> Option<usize> {
        misleading(&pattern.chars().collect::<Vec<_>>(), unicode)
    }

    #[test]
    fn misleading_sequences_in_classes_are_found() {
        assert_eq!(find("[\\uD83D\\uDE00]", false), Some(1));
        assert_eq!(find("[\\uD83D\\uDE00]", true), None);
        assert_eq!(find("a[e\u{301}]", false), Some(2));
        assert_eq!(find("[\u{1F1EF}\u{1F1F5}]", true), Some(1));
        assert_eq!(find("[\\u{1F44D}\\u{1F3FB}]", true), Some(1));
        assert_eq!(find("[abc]", true), None);
        assert_eq!(find("[\\u0300-\\u036f]", false), None);
        assert_eq!(find("[\\u0300\\u0301]", false), None);
    }
}
