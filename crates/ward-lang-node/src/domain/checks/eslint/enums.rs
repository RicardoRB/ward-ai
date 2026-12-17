//! The eslint check of enums that mix string and numeric members.

use super::tree::{child_of, has_child};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// What a member's value is: a string literal, or a number (a numeric literal, or no value).
/// Another expression decides nothing.
fn member_value(member: &SyntaxNode) -> Option<bool> {
    let Some(value) = child_of(member, "singleExpression") else {
        return Some(false);
    };
    let literal = child_of(value, "literal")?;
    if has_child(literal, "StringLiteral") {
        Some(true)
    } else {
        has_child(literal, "numericLiteral").then_some(false)
    }
}

fn members(declaration: &SyntaxNode) -> Vec<bool> {
    let Some(list) = child_of(declaration, "enumBody").and_then(|body| child_of(body, "enumMemberList")) else {
        return Vec::new();
    };
    list.children
        .iter()
        .filter(|member| member.kind == "enumMember")
        .filter_map(member_value)
        .collect()
}

/// Reports an enum with both string and numeric members, like typescript-eslint `no-mixed-enums`.
#[derive(Debug, Clone)]
pub struct MixedEnumsCheck {
    message: String,
}

impl MixedEnumsCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind == "enumDeclaration" {
            let values = members(node);
            if values.contains(&true) && values.contains(&false) {
                matches.push(RuleMatch::at(node.span, self.message.clone()));
            }
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }
}

impl RuleCheck for MixedEnumsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}
