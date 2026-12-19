//! Reports a namespace or enum qualifier written inside that namespace or enum, where the member
//! alone names the same thing: `A.B` inside `namespace A { export type B = number }` or inside
//! `enum A { B, C = A.B }`.
//!
//! The qualifier counts as unnecessary only when the member is declared once in the body (an exported
//! declaration, or an enum member) and the qualifier name is not declared again inside it, so no inner
//! name can capture the unqualified member.
//!
//! shortcut: reads the exports of one block of a namespace, not of the other blocks it merges with,
//! and dotted namespace names (`namespace A.B`); upgrade by joining the merged blocks.

use crate::domain::project::occurrences::{Role, occurrences};
use crate::domain::project::tokens::{IDENTIFIER, Tokens, signed};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const OPEN: &str = "{";
const CLOSE: &str = "}";
const DOT: &str = ".";
const COMMA: &str = ",";
const EXPORT: &str = "export";
const DECLARATIONS: [&str; 9] = ["const", "let", "var", "function", "class", "interface", "type", "enum", "namespace"];

/// The check; `{value}` of the message is the qualifier.
#[derive(Debug, Clone)]
pub struct UnnecessaryQualifierCheck {
    message: String,
}

impl UnnecessaryQualifierCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// A body: the token range between the braces of `namespace name { }` or `enum name { }`.
struct Body {
    name: String,
    enumeration: bool,
    open: isize,
    close: isize,
}

fn bodies(tokens: &Tokens<'_>) -> Vec<Body> {
    let mut found = Vec::new();
    for i in 0..signed(tokens.len()) {
        let enumeration = tokens.is_keyword(i, "enum");
        if (enumeration || tokens.is_keyword(i, "namespace"))
            && tokens.kind(i + 1) == IDENTIFIER
            && tokens.is_punctuation(i + 2, OPEN)
            && let Some(close) = closing(tokens, i + 2)
        {
            found.push(Body { name: tokens.text(i + 1).to_owned(), enumeration, open: i + 2, close });
        }
    }
    found
}

fn closing(tokens: &Tokens<'_>, open: isize) -> Option<isize> {
    let mut depth = 0;
    for j in open..signed(tokens.len()) {
        if tokens.is_punctuation(j, OPEN) {
            depth += 1;
        } else if tokens.is_punctuation(j, CLOSE) {
            depth -= 1;
            if depth == 0 {
                return Some(j);
            }
        }
    }
    None
}

/// The member names of the body, read at its outer depth.
fn members(tokens: &Tokens<'_>, body: &Body) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut depth = 0;
    for j in body.open..=body.close {
        if tokens.is_punctuation(j, OPEN) {
            depth += 1;
        } else if tokens.is_punctuation(j, CLOSE) {
            depth -= 1;
        } else if depth == 1 && tokens.kind(j) == IDENTIFIER && is_member(tokens, j, body.enumeration) {
            found.insert(tokens.text(j).to_owned());
        }
    }
    found
}

fn is_member(tokens: &Tokens<'_>, j: isize, enumeration: bool) -> bool {
    if enumeration {
        return tokens.is_punctuation(j - 1, OPEN) || tokens.is_punctuation(j - 1, COMMA);
    }
    j >= 2 && tokens.is_keyword(j - 2, EXPORT) && DECLARATIONS.contains(&tokens.text(j - 1))
}

impl RuleCheck for UnnecessaryQualifierCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let tokens = Tokens::of(root);
        let seen = occurrences(root);
        let mut found = Vec::new();
        for body in bodies(&tokens) {
            let (start, end) = (tokens.span(body.open).start_offset(), tokens.span(body.close).end_offset());
            let inside = |offset: usize| offset >= start && offset <= end;
            let declared = |name: &str| {
                seen.iter().filter(|o| o.role == Role::Other && !o.after_dot && o.name == name && inside(o.span.start_offset())).count()
            };
            if declared(&body.name) > 0 {
                continue;
            }
            let members = members(&tokens, &body);
            for i in body.open..body.close {
                if tokens.kind(i) == IDENTIFIER
                    && tokens.text(i) == body.name
                    && tokens.text(i - 1) != DOT
                    && tokens.text(i + 1) == DOT
                    && tokens.kind(i + 2) == IDENTIFIER
                    && members.contains(tokens.text(i + 2))
                    && declared(tokens.text(i + 2)) == 1
                {
                    found.push(RuleMatch::at(tokens.span(i), self.message.replace("{value}", &body.name)));
                }
            }
        }
        found
    }
}
