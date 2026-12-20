//! The checks of non-null assertions and of literal types that repeat a literal value.

use super::text::{
    INFIX_PARTS, TYPED_DECLARATION_PARTS, children_of, has_token, is_token, last, nodes_of, text_of,
};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_engine::domain::rule::RuleMatch;

const ASSERTION: &str = "!";
const EXPRESSION: &str = "singleExpression";

/// Whether `node` ends with a non-null assertion on an expression operand, which it returns.
fn asserted_operand(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if !is_token(last(node), ASSERTION) || node.children.len() < 2 {
        return None;
    }
    node.children
        .first()
        .filter(|operand| operand.kind == EXPRESSION)
}

/// Reports a non-null assertion applied to another non-null assertion, such as `a!!`.
#[derive(Debug, Clone)]
pub struct ExtraNonNullAssertionCheck {
    message: String,
}

impl ExtraNonNullAssertionCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for ExtraNonNullAssertionCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter(|node| {
                asserted_operand(node).is_some_and(|operand| is_token(last(operand), ASSERTION))
            })
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// Reports a non-null assertion on a parenthesized optional chain, such as `(a?.b)!`.
#[derive(Debug, Clone)]
pub struct NonNullOptionalChainCheck {
    message: String,
}

impl NonNullOptionalChainCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    /// The chain inside its parentheses, or the chain itself when it has no parentheses.
    fn reported_span(operand: &SyntaxNode) -> Span {
        if Self::is_parenthesized_chain(operand) {
            operand.children[1].span
        } else {
            operand.span
        }
    }

    fn is_parenthesized_chain(operand: &SyntaxNode) -> bool {
        is_token(operand.children.first(), "(")
            && operand.children.len() > 2
            && Self::is_optional_chain(&operand.children[1])
    }

    /// Whether the expression between the parentheses is one optional chain, not an operation that
    /// has a chain as its left operand, such as `a?.b || c` or the comma expression `a?.b, c`.
    fn is_optional_chain(sequence: &SyntaxNode) -> bool {
        sequence.children.len() == 1 && Self::ends_in_optional_chain(&sequence.children[0])
    }

    /// Whether `expression` is a chain that contains `?.`: it follows the object of each member,
    /// index, call or assertion, and stops at any other operation.
    fn ends_in_optional_chain(expression: &SyntaxNode) -> bool {
        let mut current = Some(expression);
        while let Some(node) = current.filter(|node| node.kind == EXPRESSION) {
            if Self::has_optional_tokens(node) {
                return true;
            }
            current = Self::chain_object(node);
        }
        false
    }

    /// The object a member access, index, call or assertion applies to.
    fn chain_object(node: &SyntaxNode) -> Option<&SyntaxNode> {
        node.children
            .get(1)
            .filter(|next| Self::continues_chain(next))
            .and_then(|_| node.children.first())
    }

    fn continues_chain(next: &SyntaxNode) -> bool {
        matches!(next.kind.as_str(), "arguments" | "typeArguments")
            || [".", "[", ASSERTION]
                .iter()
                .any(|token| is_token(Some(next), token))
    }

    fn has_optional_tokens(node: &SyntaxNode) -> bool {
        has_token(node, "?.") || (has_token(node, "?") && has_token(node, "."))
    }
}

impl RuleCheck for NonNullOptionalChainCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter_map(asserted_operand)
            .filter(|operand| {
                Self::is_parenthesized_chain(operand) || Self::ends_in_optional_chain(operand)
            })
            .map(|operand| RuleMatch::at(Self::reported_span(operand), self.message.clone()))
            .collect()
    }
}

static LITERAL: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new("'[^']*'|\"[^\"]*\"|-?[0-9][0-9_.]*|true|false")
});

/// Reports a literal type that repeats a literal value, where `as const` would do.
#[derive(Debug, Clone)]
pub struct PreferAsConstCheck {
    message: String,
}

impl PreferAsConstCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn assertion_type(node: &SyntaxNode) -> Option<&SyntaxNode> {
        let parts = &node.children;
        (parts.len() == INFIX_PARTS
            && is_token(parts.get(1), "as")
            && is_same_literal(&parts[0], &parts[2]))
            .then(|| &parts[2])
    }

    fn declared_type(node: &SyntaxNode) -> Option<&SyntaxNode> {
        let annotations = children_of(node, "typeAnnotation");
        let init = last(node)?;
        if annotations.len() != 1 || node.children.len() != TYPED_DECLARATION_PARTS {
            return None;
        }
        last(annotations[0]).filter(|ty| is_same_literal(init, ty))
    }
}

fn is_same_literal(value: &SyntaxNode, ty: &SyntaxNode) -> bool {
    let text = text_of(value);
    LITERAL.is_whole_match(&text) && text == text_of(ty)
}

impl RuleCheck for PreferAsConstCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let asserted = nodes_of(root, EXPRESSION)
            .into_iter()
            .filter_map(Self::assertion_type);
        let declared = nodes_of(root, "variableDeclaration")
            .into_iter()
            .filter_map(Self::declared_type);
        asserted
            .chain(declared)
            .map(|ty| RuleMatch::at(ty.span, self.message.clone()))
            .collect()
    }
}
