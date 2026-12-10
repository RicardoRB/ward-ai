//! The checks of the members of a written union or intersection type.

use super::text::{is_token, text_of};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const OPERATION: &str = "unionOrIntersectionOrPrimaryType";
const UNION: &str = "|";
const INTERSECTION: &str = "&";
const TYPE: &str = "{type}";

/// The operator of a union or intersection node, or none for another type.
fn operator_of(node: &SyntaxNode) -> Option<&'static str> {
    if node.kind != OPERATION {
        return None;
    }
    node.children.iter().find_map(|child| {
        if is_token(Some(child), UNION) {
            Some(UNION)
        } else if is_token(Some(child), INTERSECTION) {
            Some(INTERSECTION)
        } else {
            None
        }
    })
}

/// The constituents of a union or intersection node joined by `operator`, nested ones flattened.
fn gather<'a>(node: &'a SyntaxNode, operator: &str) -> Vec<&'a SyntaxNode> {
    let mut out = Vec::new();
    collect(node, operator, &mut out);
    out
}

fn collect<'a>(node: &'a SyntaxNode, operator: &str, out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if operator_of(child) == Some(operator) {
            collect(child, operator, out);
        } else if !is_token(Some(child), operator) {
            out.push(child);
        }
    }
}

/// Visits every union or intersection of `node`, outermost first, with its constituents; the
/// constituents are visited in turn.
fn visit<'a>(node: &'a SyntaxNode, found: &mut dyn FnMut(&'static str, &[&'a SyntaxNode])) {
    let Some(operator) = operator_of(node) else {
        node.children.iter().for_each(|child| visit(child, found));
        return;
    };
    let constituents = gather(node, operator);
    found(operator, &constituents);
    constituents
        .into_iter()
        .for_each(|constituent| visit(constituent, found));
}

/// Reports a union or intersection constituent that repeats an earlier constituent of the same
/// type.
#[derive(Debug, Clone)]
pub struct DuplicateConstituentsCheck {
    ignore_unions: bool,
    ignore_intersections: bool,
    message: String,
}

impl DuplicateConstituentsCheck {
    /// The check with the rule's options and message.
    #[must_use]
    pub const fn new(ignore_unions: bool, ignore_intersections: bool, message: String) -> Self {
        Self {
            ignore_unions,
            ignore_intersections,
            message,
        }
    }

    fn is_ignored(&self, operator: &str) -> bool {
        if operator == UNION {
            self.ignore_unions
        } else {
            self.ignore_intersections
        }
    }

    fn check_chain(&self, constituents: &[&SyntaxNode], out: &mut Vec<RuleMatch>) {
        let mut seen = BTreeSet::new();
        for constituent in constituents {
            let text = text_of(constituent);
            if !seen.insert(text.clone()) {
                let message = self
                    .message
                    .replace(TYPE, &text)
                    .replace("{previous}", &text);
                out.push(RuleMatch::at(constituent.span, message));
            }
        }
    }
}

impl RuleCheck for DuplicateConstituentsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut out = Vec::new();
        visit(root, &mut |operator, constituents| {
            if !self.is_ignored(operator) {
                self.check_chain(constituents, &mut out);
            }
        });
        out
    }
}

const ANY: &str = "any";
const UNKNOWN: &str = "unknown";
const NEVER: &str = "never";
const PRIMITIVES: [&str; 4] = ["string", "number", "boolean", "bigint"];

/// Reports a constituent of a written union or intersection type that does nothing or overrides
/// the others: `any`, `unknown` or `never` beside other members, a literal beside its primitive in
/// a union, and a primitive beside its literal in an intersection. Aliases are not resolved, so
/// only written constituents count.
#[derive(Debug, Clone)]
pub struct RedundantConstituentsCheck {
    message: String,
}

impl RedundantConstituentsCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// Whether a constituent does nothing or overrides the others of its type.
fn is_redundant(operator: &str, text: &str, texts: &BTreeSet<String>) -> bool {
    if text == ANY || text == UNKNOWN || text == NEVER {
        return texts.len() > 1;
    }
    if operator == UNION {
        return primitive_of(text).is_some_and(|primitive| texts.contains(primitive));
    }
    PRIMITIVES.contains(&text) && texts.iter().any(|other| primitive_of(other) == Some(text))
}

/// The primitive a literal type belongs to; none for a primitive or another type.
fn primitive_of(text: &str) -> Option<&'static str> {
    if PRIMITIVES.contains(&text) {
        return None;
    }
    if text.starts_with('\'') || text.starts_with('"') {
        return Some("string");
    }
    if text == "true" || text == "false" {
        return Some("boolean");
    }
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.starts_with(|c: char| c.is_ascii_digit()) {
        let bigint = digits
            .strip_suffix('n')
            .is_some_and(|body| !body.is_empty() && body.chars().all(|c| c.is_ascii_digit()));
        return Some(if bigint { "bigint" } else { "number" });
    }
    None
}

impl RuleCheck for RedundantConstituentsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut out = Vec::new();
        visit(root, &mut |operator, constituents| {
            let texts: BTreeSet<String> = constituents.iter().map(|node| text_of(node)).collect();
            for constituent in constituents {
                let text = text_of(constituent);
                if is_redundant(operator, &text, &texts) {
                    out.push(RuleMatch::at(
                        constituent.span,
                        self.message.replace(TYPE, &text),
                    ));
                }
            }
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_literal_belongs_to_its_primitive() {
        assert_eq!(primitive_of("'a'"), Some("string"));
        assert_eq!(primitive_of("-12n"), Some("bigint"));
        assert_eq!(primitive_of("1.5"), Some("number"));
        assert_eq!(primitive_of("1n2"), Some("number"));
        assert_eq!(primitive_of("false"), Some("boolean"));
        assert_eq!(primitive_of("number"), None);
        assert_eq!(primitive_of("Foo"), None);
    }
}
