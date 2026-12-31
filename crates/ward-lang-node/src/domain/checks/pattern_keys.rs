//! A property that a destructuring pattern reads is a name of the value read, not a new one.

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const PATTERN: &str = "objectLiteral";
const PROPERTY: &str = "propertyAssignment";

/// The findings of another check, without those at a property of a destructuring pattern.
#[derive(Debug, Clone)]
pub struct OutsidePatternKeysCheck<C>(C);

impl<C> OutsidePatternKeysCheck<C> {
    /// The check over the findings of `inner`.
    #[must_use]
    pub const fn new(inner: C) -> Self {
        Self(inner)
    }
}

impl<C: RuleCheck> RuleCheck for OutsidePatternKeysCheck<C> {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut keys = BTreeSet::new();
        patterns(root, &mut keys);
        let mut found = self.0.matches(root, unit);
        found.retain(|matched| {
            matched.span.is_none_or(|span| !keys.contains(&(span.start_offset(), span.end_offset())))
        });
        found
    }
}

/// The spans of the properties of every pattern under `node`.
fn patterns(node: &SyntaxNode, keys: &mut BTreeSet<(usize, usize)>) {
    if let Some(target) = pattern_of(node) {
        read_keys(target, keys);
    }
    node.children.iter().for_each(|child| patterns(child, keys));
}

/// The part of a node that takes a value apart: the name of a declaration or of a parameter, the
/// left side of `=` and the variable of a `for .. of`.
fn pattern_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.kind.as_str() {
        "variableDeclaration" | "assignable" | "bindingPattern" => node.children.first(),
        "singleExpression" => match node.children.as_slice() {
            [left, operator, _] if operator.kind == "'='" => Some(left),
            _ => None,
        },
        _ => None,
    }
}

/// The properties of a pattern, without the object literals of its default values.
fn read_keys(node: &SyntaxNode, keys: &mut BTreeSet<(usize, usize)>) {
    if node.kind == "singleExpression"
        && let [left, operator, _] = node.children.as_slice()
        && operator.kind == "'='"
    {
        read_keys(left, keys);
        return;
    }
    if node.kind == PROPERTY && node.children.iter().any(|child| child.kind == "':'") {
        keys.insert((node.span.start_offset(), node.span.end_offset()));
    }
    let holds = matches!(node.kind.as_str(), PATTERN | PROPERTY | "singleExpression" | "arrayLiteral" | "arrayElement" | "elementList" | "expressionSequence");
    if holds {
        node.children.iter().for_each(|child| read_keys(child, keys));
    }
}
