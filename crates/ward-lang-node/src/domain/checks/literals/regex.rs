//! The checks of `RegExp` calls: invalid patterns and flags, and calls a literal can replace.

use super::{leaf_text, nodes_of, regex_syntax};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const ESCAPE_KEYS: &str = "ntrbfv0";
const ESCAPE_VALUES: [char; 7] = ['\n', '\t', '\r', '\u{8}', '\u{c}', '\u{b}', '\0'];
const ARGUMENTS: &str = "arguments";
const ARGUMENT: &str = "argument";
const ARGUMENT_LIST: &str = "argumentList";
const SINGLE: &str = "singleExpression";
const IDENTIFIER: &str = "identifier";
const NEW: &str = "new";
const REGEXP: &str = "RegExp";
const STRING: &str = "StringLiteral";
const REGEX_TOKEN: &str = "RegularExpressionLiteral";
const LITERAL: &str = "literal";
const CALL_SIZE: usize = 2;
const NEW_SIZE: usize = 3;

/// Reports a call of `RegExp` with a string pattern or flags that the regular expression is not
/// valid with, like ESLint `no-invalid-regexp`; the message is the reason.
#[derive(Debug, Clone)]
pub struct InvalidRegexpCheck {
    allowed_flags: BTreeSet<String>,
}

impl InvalidRegexpCheck {
    /// The check; `allowed_flags` are the flags a constructor call may use beyond the valid ones.
    #[must_use]
    pub const fn new(allowed_flags: BTreeSet<String>) -> Self {
        Self { allowed_flags }
    }

    /// The reason the first argument or the flags are invalid, when they are string literals.
    fn reason(&self, arguments: &SyntaxNode) -> Option<String> {
        let values = argument_values(arguments);
        let pattern = string_value(values.first()?)?;
        regex_syntax::problem(&pattern).or_else(|| {
            let flags = string_value(values.get(1)?)?;
            regex_syntax::flag_problem(&flags, &self.allowed_flags)
        })
    }
}

/// The arguments of a call of `RegExp`, when the node is one.
fn construction(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let children = &node.children;
    if children.len() == CALL_SIZE
        && children[1].kind == ARGUMENTS
        && leaf_text(&children[0]) == REGEXP
    {
        return Some(&children[1]);
    }
    let constructed = children.len() == NEW_SIZE
        && leaf_text(&children[0]) == NEW
        && leaf_text(&children[1]) == REGEXP
        && children[2].kind == ARGUMENTS;
    constructed.then(|| &children[2])
}

/// The expressions of an argument list, one per argument.
fn argument_values(arguments: &SyntaxNode) -> Vec<&SyntaxNode> {
    arguments
        .children
        .iter()
        .flat_map(|child| {
            if child.kind == ARGUMENT_LIST {
                child.children.iter().collect::<Vec<_>>()
            } else {
                vec![child]
            }
        })
        .filter(|item| item.kind == ARGUMENT)
        .filter_map(|item| item.children.iter().find(|c| c.kind == SINGLE))
        .collect()
}

/// The value of a string literal expression, with its JavaScript escapes read.
fn string_value(expression: &SyntaxNode) -> Option<String> {
    let [literal] = expression.children.as_slice() else {
        return None;
    };
    if literal.kind != LITERAL {
        return None;
    }
    literal
        .children
        .iter()
        .find(|child| child.kind == STRING)
        .map(|token| unquote(&leaf_text(token)))
}

/// The text of a string literal without its quotes, with the simple escapes read.
fn unquote(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let body = chars.get(1..chars.len().saturating_sub(1)).unwrap_or(&[]);
    let mut out = String::new();
    let mut index = 0;
    while index < body.len() {
        if body[index] == '\\' && index + 1 < body.len() {
            out.push(escaped(body[index + 1]));
            index += 2;
        } else {
            out.push(body[index]);
            index += 1;
        }
    }
    out
}

/// The character that a backslash escape stands for; other escapes stand for themselves.
fn escaped(next: char) -> char {
    ESCAPE_KEYS
        .chars()
        .position(|key| key == next)
        .map_or(next, |index| ESCAPE_VALUES[index])
}

impl RuleCheck for InvalidRegexpCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        nodes_of(root, &[SINGLE])
            .into_iter()
            .filter_map(|node| {
                let found = self.reason(construction(node)?)?;
                Some(RuleMatch::at(node.span, found))
            })
            .collect()
    }
}

/// Reports a `RegExp` call that a regular expression literal can replace, like ESLint
/// `prefer-regex-literals`: a call with one or two static string arguments. With
/// `disallow_redundant_wrapping` set, a call that wraps a regular expression literal is reported
/// too, when its second argument, if any, is a string.
#[derive(Debug, Clone)]
pub struct PreferRegexLiteralsCheck {
    disallow_redundant_wrapping: bool,
    message: String,
}

impl PreferRegexLiteralsCheck {
    /// The check.
    #[must_use]
    pub const fn new(disallow_redundant_wrapping: bool, message: String) -> Self {
        Self {
            disallow_redundant_wrapping,
            message,
        }
    }

    fn reportable(&self, arguments: &[&SyntaxNode]) -> bool {
        if arguments.is_empty() || arguments.len() > 2 {
            return false;
        }
        let first = lone_token(arguments[0]);
        if first == STRING {
            return arguments
                .iter()
                .all(|argument| lone_token(argument) == STRING);
        }
        self.disallow_redundant_wrapping
            && first == REGEX_TOKEN
            && arguments
                .get(1)
                .is_none_or(|second| lone_token(second) == STRING)
    }
}

fn is_regexp_call(call: &SyntaxNode) -> bool {
    call.children.iter().any(|child| {
        (child.kind == SINGLE || child.kind == IDENTIFIER) && leaf_text(child) == REGEXP
    })
}

/// The argument nodes of a call; TypeScript wraps several of them in an argument list.
fn arguments_of(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut arguments = Vec::new();
    for child in call.children.iter().filter(|child| child.kind == ARGUMENTS) {
        for item in &child.children {
            if item.kind == ARGUMENT_LIST {
                arguments.extend(item.children.iter().filter(|a| a.kind == ARGUMENT));
            } else if item.kind == ARGUMENT {
                arguments.push(item);
            }
        }
    }
    arguments
}

/// The kind of the literal token that is the whole argument; empty when the argument is anything
/// else, such as a concatenation that merely starts with a literal.
fn lone_token(argument: &SyntaxNode) -> &str {
    let Some(expression) = argument.children.iter().find(|c| c.kind == SINGLE) else {
        return "";
    };
    match expression.children.as_slice() {
        [literal] if literal.kind == LITERAL => match literal.children.as_slice() {
            [token] => &token.kind,
            _ => "",
        },
        _ => "",
    }
}

impl RuleCheck for PreferRegexLiteralsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        nodes_of(root, &[SINGLE])
            .into_iter()
            .filter(|node| is_regexp_call(node) && self.reportable(&arguments_of(node)))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}
