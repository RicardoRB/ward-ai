//! The checks of the escapes of string, template and regular expression literals.

use super::{all_leaves, char_span, last_index, leaf_text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text};
use ward_analysis_engine::domain::rule::RuleMatch;

const STRING: &str = "StringLiteral";
const REGEX: &str = "RegularExpressionLiteral";
const TEMPLATE: &str = "templateStringLiteral";
const ATOM: &str = "TemplateStringAtom";
const ESCAPE_ATOM: &str = "TemplateStringEscapeAtom";
const SUBSTITUTION: &str = "TemplateStringStartExpression";
const BACKSLASH: char = '\\';
const SLASH: char = '/';
const VALUE: &str = "{value}";
const RAW_TAG: &str = "String.raw";
const ESCAPE_WIDTH: usize = 2;

const LINE_TERMINATORS: &str = "\n\r\u{2028}\u{2029}";
const ESCAPE_CHARS: &str = "bfnrtvxu0";
const REGEX_LETTERS: &str = "bBdDfnrsStvwWcxukpP";
const REGEX_OUTSIDE: &str = "^$.*+?()[]{}|/";
const REGEX_INSIDE: &str = "]-";
const UNCERTAIN: &str = "0123456789^[";

/// The characters that a backslash may escape in each context without being useless, as ESLint
/// `no-useless-escape` reads them. Digits and the characters that are not certain are never
/// reported.
#[derive(Debug, Clone)]
struct EscapeRules {
    allowed_regex_characters: BTreeSet<String>,
}

impl EscapeRules {
    fn allowed(&self, c: char) -> bool {
        self.allowed_regex_characters.contains(&c.to_string())
    }

    /// Whether a string literal escape of `c` is valid for the given quote.
    fn string(&self, c: char, quote: char) -> bool {
        c == quote
            || c == BACKSLASH
            || ESCAPE_CHARS.contains(c)
            || LINE_TERMINATORS.contains(c)
            || UNCERTAIN.contains(c)
            || self.allowed(c)
    }

    /// Whether a template literal escape of `c` is valid.
    fn template(c: char, followed_by_brace: bool) -> bool {
        c == '`'
            || c == BACKSLASH
            || ESCAPE_CHARS.contains(c)
            || LINE_TERMINATORS.contains(c)
            || UNCERTAIN.contains(c)
            || c == '$' && followed_by_brace
    }

    /// Whether a regular expression escape of `c` is valid in the given context.
    fn regex(&self, c: char, in_class: bool) -> bool {
        if REGEX_LETTERS.contains(c) || UNCERTAIN.contains(c) || c == BACKSLASH {
            return true;
        }
        if self.allowed(c) {
            return true;
        }
        if in_class {
            REGEX_INSIDE.contains(c)
        } else {
            REGEX_OUTSIDE.contains(c)
        }
    }

    fn valid(&self, next: char, regex: bool, in_class: bool, quote: char) -> bool {
        if regex {
            self.regex(next, in_class)
        } else {
            self.string(next, quote)
        }
    }

    /// The character class state after a step: an escape keeps it, a regular expression
    /// character moves it.
    fn class_state(regex: bool, escape: bool, in_class: bool, c: char) -> bool {
        if regex && !escape {
            c == '[' || in_class && c != ']'
        } else {
            in_class
        }
    }
}

/// Moves a line and column past one character, starting a new line after a line terminator.
fn advance(position: &mut (usize, usize), c: char) {
    if LINE_TERMINATORS.contains(c) {
        position.0 += 1;
        position.1 = 1;
    } else {
        position.1 += 1;
    }
}

/// Reports a backslash that escapes a character which needs no escape, like ESLint
/// `no-useless-escape`, in string literals, template literals and regular expression literals.
/// A template tagged `String.raw` is left alone.
#[derive(Debug, Clone)]
pub struct UselessEscapeCheck {
    rules: EscapeRules,
    message: String,
}

impl UselessEscapeCheck {
    /// The check; `message` names the escaped character as `{value}`.
    #[must_use]
    pub const fn new(allowed_regex_characters: BTreeSet<String>, message: String) -> Self {
        Self {
            rules: EscapeRules {
                allowed_regex_characters,
            },
            message,
        }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if is_raw_tagged(node) {
            return;
        }
        if node.kind == TEMPLATE {
            self.template(node, matches);
        } else if node.kind == STRING || node.kind == REGEX {
            self.token(node, matches);
        } else {
            for child in &node.children {
                self.collect(child, matches);
            }
        }
    }

    /// The escapes of a string or regular expression token, read from its text.
    fn token(&self, token: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let chars: Vec<char> = leaf_text(token).chars().collect();
        let Some(&quote) = chars.first() else {
            return;
        };
        let regex = token.kind == REGEX;
        let body_end = if regex {
            last_index(&chars, SLASH).unwrap_or(0)
        } else {
            chars.len() - 1
        };
        let mut position = (token.span.start_line(), token.span.start_column());
        advance(&mut position, quote);
        let mut in_class = false;
        let mut index = 1;
        while index < body_end {
            let c = chars[index];
            let escape = c == BACKSLASH && index + 1 < body_end;
            let consumed = if escape { ESCAPE_WIDTH } else { 1 };
            if escape && !self.rules.valid(chars[index + 1], regex, in_class, quote) {
                let offset = token.span.start_offset() + index;
                if let Some(span) = char_span(position.0, position.1, offset) {
                    matches.push(RuleMatch::at(span, self.message(chars[index + 1])));
                }
            }
            in_class = EscapeRules::class_state(regex, escape, in_class, c);
            chars[index..index + consumed]
                .iter()
                .for_each(|step| advance(&mut position, *step));
            index += consumed;
        }
    }

    /// The escapes of a template literal, a run of atoms with substitutions.
    fn template(&self, template: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let mut chars = Vec::new();
        let mut positions = Vec::new();
        for atom in all_leaves(template) {
            append_atom(atom, &mut chars, &mut positions);
        }
        let mut index = 0;
        while index + 1 < chars.len() {
            if chars[index] == BACKSLASH {
                let next = chars[index + 1];
                let brace = chars.get(index + 2) == Some(&'{');
                if !EscapeRules::template(next, brace) {
                    let (line, column, offset) = positions[index];
                    if let Some(span) = char_span(line, column, offset) {
                        matches.push(RuleMatch::at(span, self.message(next)));
                    }
                }
                index += ESCAPE_WIDTH;
            } else {
                index += 1;
            }
        }
    }

    fn message(&self, escaped: char) -> String {
        self.message.replace(VALUE, &escaped.to_string())
    }
}

/// `String.raw` followed by a template: a backslash is a character of the string, never an
/// escape.
fn is_raw_tagged(node: &SyntaxNode) -> bool {
    node.children.len() == 2
        && node.children[1].kind == TEMPLATE
        && text(&node.children[0]) == RAW_TAG
}

/// Appends the characters of a literal or substitution atom, each with its own position.
fn append_atom(
    atom: &SyntaxNode,
    chars: &mut Vec<char>,
    positions: &mut Vec<(usize, usize, usize)>,
) {
    if ![ATOM, ESCAPE_ATOM, SUBSTITUTION].contains(&atom.kind.as_str()) {
        return;
    }
    for (index, c) in leaf_text(atom).chars().enumerate() {
        chars.push(c);
        positions.push((
            atom.span.start_line(),
            atom.span.start_column() + index,
            atom.span.start_offset() + index,
        ));
    }
}

impl RuleCheck for UselessEscapeCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}

const QUOTES: &str = "'\"`";

/// Reports escape sequences in string literals that ESLint's legacy-escape rules report: an octal
/// escape such as `\1` (at the string's opening quote, as ESLint `no-octal-escape` does), or a
/// decimal escape `\8` or `\9` (at the backslash, as ESLint `no-nonoctal-decimal-escape` does).
/// The source is read line by line; strings are single-line.
#[derive(Debug, Clone)]
pub struct StringEscapeCheck {
    decimal: bool,
    message: String,
}

impl StringEscapeCheck {
    /// The check; `decimal` reports the decimal escapes `\8` and `\9` instead of the octal ones.
    #[must_use]
    pub const fn new(decimal: bool, message: String) -> Self {
        Self { decimal, message }
    }

    /// Scans one line for the strings on it, and reports the escapes inside each.
    fn scan(&self, line: &[char], number: usize, start: usize, matches: &mut Vec<RuleMatch>) {
        let mut index = 0;
        while index < line.len() {
            let Some(open) = (index..line.len()).find(|at| QUOTES.contains(line[*at])) else {
                return;
            };
            index = self.string_end(line, open, (number, start), matches);
        }
    }

    /// Reports the escapes of the string opened at `open`; returns the index after it.
    fn string_end(
        &self,
        line: &[char],
        open: usize,
        place: (usize, usize),
        matches: &mut Vec<RuleMatch>,
    ) -> usize {
        let quote = line[open];
        let mut index = open + 1;
        while index < line.len() {
            let c = line[index];
            if c == BACKSLASH && index + 1 < line.len() {
                if let Some(column) = self.report_column(line, index, open)
                    && let Some(span) = char_span(place.0, column + 1, place.1 + column)
                {
                    matches.push(RuleMatch::at(span, self.message.clone()));
                }
                index += ESCAPE_WIDTH;
            } else if c == quote {
                return index + 1;
            } else {
                index += 1;
            }
        }
        line.len()
    }

    /// The column to report for the escape at `backslash`, or `None` when it is not reported.
    fn report_column(&self, line: &[char], backslash: usize, string_start: usize) -> Option<usize> {
        if self.decimal {
            let next = line[backslash + 1];
            return (next == '8' || next == '9').then_some(backslash);
        }
        is_octal(line, backslash + 1).then_some(string_start)
    }
}

/// An octal escape starts with 1 to 7, or with 0 followed by an octal digit.
fn is_octal(line: &[char], digit: usize) -> bool {
    let first = line[digit];
    ('1'..='7').contains(&first)
        || first == '0'
            && line
                .get(digit + 1)
                .is_some_and(|next| ('0'..='7').contains(next))
}

impl RuleCheck for StringEscapeCheck {
    fn matches(&self, _root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        let mut start = 0;
        for (index, line) in unit.text().split('\n').enumerate() {
            let chars: Vec<char> = line.chars().collect();
            self.scan(&chars, index + 1, start, &mut matches);
            start += chars.len() + 1;
        }
        matches
    }
}
