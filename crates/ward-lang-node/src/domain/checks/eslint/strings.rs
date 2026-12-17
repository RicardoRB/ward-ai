//! The eslint checks of string and regular expression literals.

use super::tree::leaf_text;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const SINGLE: &str = "singleExpression";

/// Whether `expression` is a string or template literal.
fn is_text_literal(expression: &SyntaxNode) -> bool {
    let [literal] = expression.children.as_slice() else {
        return false;
    };
    literal.kind == "literal"
        && literal
            .children
            .first()
            .is_some_and(|inner| inner.kind == "StringLiteral" || inner.kind == "templateStringLiteral")
}

/// The operands of `left + right`.
fn plus_operands(expression: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    match expression.children.as_slice() {
        [left, plus, right] if expression.kind == SINGLE && plus.kind == "'+'" => Some((left, right)),
        _ => None,
    }
}

/// The literal that ends the left operand of a `+` chain, when it is one.
fn last_literal(left: &SyntaxNode) -> Option<&SyntaxNode> {
    if is_text_literal(left) {
        return Some(left);
    }
    plus_operands(left).and_then(|(_, right)| is_text_literal(right).then_some(right))
}

/// Reports two string literals joined by `+` on one line, like ESLint `no-useless-concat`.
#[derive(Debug, Clone)]
pub struct UselessConcatCheck {
    message: String,
}

impl UselessConcatCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if let Some((left, right)) = plus_operands(node)
            && is_text_literal(right)
            && last_literal(left).is_some_and(|text| text.span.end_line() == right.span.start_line())
        {
            matches.push(RuleMatch::at(node.span, self.message.clone()));
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }
}

impl RuleCheck for UselessConcatCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}

/// Whether the pattern between the slashes of a regular expression literal has a capture group
/// that is neither named nor a lookaround.
fn has_unnamed_group(pattern: &str) -> bool {
    let chars: Vec<char> = pattern.chars().collect();
    let mut in_class = false;
    let mut index = 0;
    while index < chars.len() {
        match chars[index] {
            '\\' => index += 1,
            '[' => in_class = true,
            ']' => in_class = false,
            '(' if !in_class && chars.get(index + 1) != Some(&'?') => return true,
            _ => {}
        }
        index += 1;
    }
    false
}

/// Reports a regular expression literal with a capture group that has no name, like ESLint
/// `prefer-named-capture-group`: `(?<name>...)` and `(?:...)` are the allowed forms.
#[derive(Debug, Clone)]
pub struct NamedCaptureGroupCheck {
    message: String,
}

impl NamedCaptureGroupCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind == "RegularExpressionLiteral" {
            let text = leaf_text(node);
            let body = text.strip_prefix('/').and_then(|rest| rest.rsplit_once('/'));
            if body.is_some_and(|(pattern, _)| has_unnamed_group(pattern)) {
                matches.push(RuleMatch::at(node.span, self.message.clone()));
            }
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }
}

impl RuleCheck for NamedCaptureGroupCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}
