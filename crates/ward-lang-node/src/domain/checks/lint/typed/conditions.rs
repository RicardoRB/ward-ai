//! The typed checks of conditions: a condition whose value is already known from its type, and a
//! condition that is not a boolean.

use super::{EXPRESSION, SEQUENCE, TypedFind, compact_parts, is_nullish_part, type_of, walk};
use crate::domain::checks::lint::text::{is_token, text_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The single expression of a sequence, or the node itself.
fn single(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind != SEQUENCE {
        return Some(node);
    }
    match node.children.as_slice() {
        [only] => Some(only),
        _ => None,
    }
}

/// The condition expressions of `root`, each with whether it heads a loop: the test of an `if`,
/// a `while` or a `do`, of a conditional expression, the operand of `!` and the left operand of
/// `&&`, `||`.
pub(super) fn conditions(root: &SyntaxNode) -> Vec<(&SyntaxNode, bool)> {
    let mut found = Vec::new();
    walk(root, None, &mut |node, _| match node.kind.as_str() {
        "ifStatement" => found.extend(node.children.iter().find(|c| c.kind == SEQUENCE).and_then(single).map(|c| (c, false))),
        "iterationStatement" if is_token(node.children.first(), "while") || is_token(node.children.first(), "do") => {
            found.extend(node.children.iter().find(|c| c.kind == SEQUENCE).and_then(single).map(|c| (c, true)));
        }
        EXPRESSION => found.extend(operand_condition(node).map(|c| (c, false))),
        _ => {}
    });
    found
}

fn operand_condition(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.children.as_slice() {
        [test, question, _, colon, _] if is_token(Some(question), "?") && is_token(Some(colon), ":") => Some(test),
        [bang, operand] if is_token(Some(bang), "!") => Some(operand),
        [left, operator, _] if is_token(Some(operator), "&&") || is_token(Some(operator), "||") => Some(left),
        _ => None,
    }
    .filter(|c| c.kind == EXPRESSION || c.kind == SEQUENCE)
}

/// Whether the node is a literal written in the condition, which other rules report.
fn is_written_literal(node: &SyntaxNode) -> bool {
    matches!(text_of(node).as_str(), "true" | "false")
}

/// Reports a condition whose type is `true` or `false`, so that it always goes one way. A `while (true)` loop is allowed.
#[derive(Debug, Clone)]
pub struct UnnecessaryConditionCheck {
    message: String,
}

impl UnnecessaryConditionCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl TypedFind for UnnecessaryConditionCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        conditions(root)
            .into_iter()
            .filter(|(node, is_loop)| {
                !is_written_literal(node)
                    && type_of(types, node).is_some_and(|ty| {
                        ty.array_depth == 0 && (ty.name == "false" || (ty.name == "true" && !is_loop))
                    })
            })
            .map(|(node, _)| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// Reports a condition whose type is `any`, `unknown`, or `boolean`, `string`, `number` or `bigint`
/// together with `null` or `undefined`: the check does not say what it means.
#[derive(Debug, Clone)]
pub struct StrictBooleanCheck {
    message: String,
}

impl StrictBooleanCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// Whether the node combines operands, so that its type is the union of theirs.
fn is_combination(node: &SyntaxNode) -> bool {
    match node.children.as_slice() {
        [_, operator, _] => ["&&", "||", "??"].iter().any(|token| is_token(Some(operator), token)),
        [_, question, ..] => is_token(Some(question), "?"),
        _ => false,
    }
}

fn is_ambiguous(name: &str) -> bool {
    let parts = compact_parts(name);
    let (nullish, kept): (Vec<&String>, Vec<&String>) = parts.iter().partition(|part| is_nullish_part(part));
    if kept.len() == 1 && nullish.is_empty() {
        return matches!(kept[0].as_str(), "any" | "unknown");
    }
    !nullish.is_empty() && kept.len() == 1 && matches!(kept[0].as_str(), "boolean" | "string" | "number" | "bigint")
}

impl TypedFind for StrictBooleanCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        conditions(root)
            .into_iter()
            .filter(|(node, _)| {
                !is_combination(node) && type_of(types, node).is_some_and(|ty| ty.array_depth == 0 && is_ambiguous(&ty.name))
            })
            .map(|(node, _)| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}
