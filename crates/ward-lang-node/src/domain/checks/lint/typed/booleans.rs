//! The typed checks of boolean values: a comparison with a boolean literal of a value that is
//! already a boolean.

use super::{EXPRESSION, TypedFind, type_of};
use crate::domain::checks::lint::text::{nodes_of, text_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::rule::RuleMatch;

const EQUALITIES: [&str; 4] = ["==", "!=", "===", "!=="];

/// Reports an equality of a value whose type is exactly `boolean` with `true` or `false`: the
/// comparison gives back the value, or its negation.
#[derive(Debug, Clone)]
pub struct BooleanLiteralCompareCheck {
    message: String,
}

impl BooleanLiteralCompareCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn is_boolean(ty: &TypeRef) -> bool {
    ty.array_depth == 0 && ty.name == "boolean"
}

fn is_literal(node: &SyntaxNode) -> bool {
    matches!(text_of(node).as_str(), "true" | "false")
}

fn compares_boolean(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
    let [left, operator, right] = node.children.as_slice() else {
        return false;
    };
    let is_boolean_value = |value: &SyntaxNode| type_of(types, value).is_some_and(is_boolean);
    EQUALITIES.contains(&text_of(operator).as_str())
        && ((is_literal(right) && is_boolean_value(left)) || (is_literal(left) && is_boolean_value(right)))
}

impl TypedFind for BooleanLiteralCompareCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter(|node| compares_boolean(types, node))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}
