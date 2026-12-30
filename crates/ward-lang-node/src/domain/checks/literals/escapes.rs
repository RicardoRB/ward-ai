//! The checks of the escapes of string, template and regular expression literals.

use super::{all_leaves, char_span, last_index, leaf_text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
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
                // `$\{` keeps the `$` and the brace from starting a substitution
                let after_dollar = next == '{' && index.checked_sub(1).is_some_and(|before| chars[before] == '$') && !dollar_is_escaped(&chars, index - 1);
                if !after_dollar && !EscapeRules::template(next, brace) {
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

/// Whether an odd run of backslashes stands before the character at `at`.
fn dollar_is_escaped(chars: &[char], at: usize) -> bool {
    chars[..at].iter().rev().take_while(|c| **c == BACKSLASH).count() % 2 == 1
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

/// Reports escape sequences in string literals that ESLint's legacy-escape rules report: an octal
/// escape such as `\1` (at the string's opening quote, as ESLint `no-octal-escape` does), or a
/// decimal escape `\8` or `\9` (at the backslash, as ESLint `no-nonoctal-decimal-escape` does).
/// Each string literal token of the syntax tree is read, so a quote inside a regular expression or a comment starts no string.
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

    /// Reports the escapes of one string literal token.
    fn token(&self, token: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let chars: Vec<char> = leaf_text(token).chars().collect();
        let mut position = (token.span.start_line(), token.span.start_column());
        let mut index = 0;
        while index < chars.len() {
            let escape = chars[index] == BACKSLASH && index + 1 < chars.len();
            if escape && let Some(span) = self.reported_span(token, &chars, index, position) {
                matches.push(RuleMatch::at(span, self.message.clone()));
            }
            let width = if escape { ESCAPE_WIDTH } else { 1 };
            chars[index..index + width]
                .iter()
                .for_each(|step| advance(&mut position, *step));
            index += width;
        }
    }

    /// The span to report for the escape at `backslash`, or `None` when it is not reported.
    fn reported_span(
        &self,
        token: &SyntaxNode,
        chars: &[char],
        backslash: usize,
        position: (usize, usize),
    ) -> Option<Span> {
        let start = token.span.start_offset();
        if self.decimal {
            let next = chars[backslash + 1];
            return (next == '8' || next == '9')
                .then(|| char_span(position.0, position.1, start + backslash))
                .flatten();
        }
        is_octal(chars, backslash + 1)
            .then(|| char_span(token.span.start_line(), token.span.start_column(), start))
            .flatten()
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
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        for leaf in all_leaves(root).into_iter().filter(|leaf| leaf.kind == STRING) {
            self.token(leaf, &mut matches);
        }
        matches
    }
}
