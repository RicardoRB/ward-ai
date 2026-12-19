//! The typed checks of type assertions `value as Type`: an assertion that narrows the type of
//! its operand, and one that only removes `null` and `undefined`.

use super::{EXPRESSION, TypedFind, compact_parts, is_nullish_part, type_of};
use crate::domain::checks::lint::text::{is_token, nodes_of, text_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::rule::RuleMatch;

/// Whether the node is an assertion, possibly in parentheses.
fn is_assertion(node: &SyntaxNode) -> bool {
    match node.children.as_slice() {
        [_, middle, _] if is_token(Some(middle), "as") => true,
        [open, inner, close] if is_token(Some(open), "(") && is_token(Some(close), ")") => {
            inner.children.iter().any(is_assertion)
        }
        _ => false,
    }
}

/// The operand and the compact parts of the target of an assertion `operand as Target` whose
/// operand has a known type without an array: the parts of its source type, then of its target.
fn assertion_parts(types: &UnitTypeFacts, node: &SyntaxNode) -> Option<(Vec<String>, Vec<String>)> {
    let [operand, keyword, target] = node.children.as_slice() else {
        return None;
    };
    if !is_token(Some(keyword), "as") || target.kind != "asExpression" {
        return None;
    }
    let source = type_of(types, operand).filter(|ty| ty.array_depth == 0 && !is_assertion(operand))?;
    let target = text_of(target);
    if matches!(target.trim(), "const" | "any" | "unknown" | "never") {
        return None;
    }
    Some((compact_parts(&source.name), compact_parts(&target)))
}

/// Reports an assertion that narrows its operand: from `unknown`, or to some of the members of
/// a union.
#[derive(Debug, Clone)]
pub struct UnsafeTypeAssertionCheck {
    message: String,
}

impl UnsafeTypeAssertionCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn narrows(source: &[String], target: &[String]) -> bool {
    if source == ["unknown"] {
        return true;
    }
    source.len() > target.len() && !source.iter().any(|part| part == "any") && target.iter().all(|part| source.contains(part))
}

impl TypedFind for UnsafeTypeAssertionCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter(|node| assertion_parts(types, node).is_some_and(|(source, target)| narrows(&source, &target)))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// Reports an assertion whose only effect is to remove `null` and `undefined` from the operand's
/// type; a non-null assertion says that.
#[derive(Debug, Clone)]
pub struct NonNullableAssertionStyleCheck {
    message: String,
}

impl NonNullableAssertionStyleCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn removes_nullish(source: &[String], target: &[String]) -> bool {
    let kept: Vec<&String> = source.iter().filter(|part| !is_nullish_part(part)).collect();
    kept.len() < source.len()
        && !kept.is_empty()
        && !source.iter().any(|part| part == "any")
        && kept.len() == target.len()
        && kept.iter().all(|part| target.contains(part))
}

impl TypedFind for NonNullableAssertionStyleCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter(|node| assertion_parts(types, node).is_some_and(|(source, target)| removes_nullish(&source, &target)))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}
