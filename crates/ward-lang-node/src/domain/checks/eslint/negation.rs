//! The eslint check of a negated left operand of `in`, `instanceof` and the ordering operators.

use super::tree::SINGLE;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const NOT: &str = "'!'";
const KEYWORD_OPERATORS: [&str; 2] = ["'in'", "'instanceof'"];
const ORDERING: [&str; 4] = ["'<'", "'>'", "'<='", "'>='"];
const BINARY_OPERANDS: usize = 3;

/// Reports a binary expression whose left operand is a negation, like ESLint
/// `no-unsafe-negation`: `!a in b` and `!a instanceof B` always, and the ordering operators when
/// asked. The TypeScript grammar nests `in` and `instanceof` one level deeper than the JavaScript
/// grammar, so both shapes are read.
#[derive(Debug, Clone)]
pub struct UnsafeNegationCheck {
    operators: Vec<&'static str>,
    message: String,
}

impl UnsafeNegationCheck {
    /// The check, with whether the ordering operators are checked too; `{value}` in the message
    /// is the operator.
    #[must_use]
    pub fn new(enforce_ordering: bool, message: String) -> Self {
        let mut operators = KEYWORD_OPERATORS.to_vec();
        if enforce_ordering {
            operators.extend(ORDERING);
        }
        Self { operators, message }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind == SINGLE
            && let Some(op) = self.operator(node)
        {
            let value = &op[1..op.len() - 1];
            matches.push(RuleMatch::at(
                node.span,
                self.message.replace("{value}", value),
            ));
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }

    fn operator<'t>(&self, node: &'t SyntaxNode) -> Option<&'t str> {
        self.javascript_shape(node)
            .or_else(|| self.typescript_shape(node))
    }

    /// `a op b` where the left operand is a singleExpression that starts with `!`.
    fn javascript_shape<'t>(&self, node: &'t SyntaxNode) -> Option<&'t str> {
        let children = &node.children;
        if children.len() < BINARY_OPERANDS || !Self::is_negation(&children[0]) {
            return None;
        }
        let kind = children[1].kind.as_str();
        self.operators.contains(&kind).then_some(kind)
    }

    fn is_negation(left: &SyntaxNode) -> bool {
        left.kind == SINGLE && left.children.first().is_some_and(|first| first.kind == NOT)
    }

    /// `!a op b` in the TypeScript grammar, where the keyword sits under identifierName.
    fn typescript_shape<'t>(&self, node: &'t SyntaxNode) -> Option<&'t str> {
        if node.children.first().is_none_or(|first| first.kind != NOT) {
            return None;
        }
        node.children
            .iter()
            .flat_map(|child| child.children.iter())
            .filter_map(Self::keyword_operator)
            .find(|keyword| self.operators.contains(keyword))
    }

    fn keyword_operator(node: &SyntaxNode) -> Option<&str> {
        if node.kind != SINGLE {
            return None;
        }
        for identifier in &node.children {
            for reserved in &identifier.children {
                for keyword in &reserved.children {
                    if identifier.kind == "identifierName"
                        && reserved.kind == "reservedWord"
                        && keyword.kind == "keyword"
                    {
                        return keyword
                            .children
                            .iter()
                            .map(|token| token.kind.as_str())
                            .find(|kind| KEYWORD_OPERATORS.contains(kind));
                    }
                }
            }
        }
        None
    }
}

impl RuleCheck for UnsafeNegationCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}
