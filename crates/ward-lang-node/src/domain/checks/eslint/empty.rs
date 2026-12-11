//! The eslint check of functions with an empty body.

use super::tree::{child_of, has_child};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const FUNCTIONS: [&str; 9] = [
    "functionDeclaration",
    "anonymousFunction",
    "methodDefinition",
    "propertyMemberDeclaration",
    "constructorDeclaration",
    "getAccessor",
    "setAccessor",
    "generatorMethod",
    "propertyAssignment",
];

/// A body is empty when it holds no statement and no comment: the TypeScript tree puts a comment
/// of an empty body beside the body in the function, the JavaScript tree inside the body.
fn is_empty(holder: &SyntaxNode) -> bool {
    child_of(holder, "functionBody").is_some_and(|body| {
        body.children.iter().all(|child| matches!(child.kind.as_str(), "'{'" | "'}'"))
            && !has_child(holder, "comment")
    })
}

/// A TypeScript constructor with a parameter property does its work in the parameter list.
fn declares_property(constructor: &SyntaxNode) -> bool {
    child_of(constructor, "formalParameterList").is_some_and(|list| {
        list.children.iter().any(|parameter| {
            parameter.kind == "formalParameterArg"
                && (has_child(parameter, "accessibilityModifier") || has_child(parameter, "'readonly'"))
        })
    })
}

/// Reports a function whose body has no statement and no comment, like ESLint `no-empty-function`
/// and its typescript-eslint extension: a constructor with a parameter property is not reported.
#[derive(Debug, Clone)]
pub struct EmptyFunctionCheck {
    message: String,
}

impl EmptyFunctionCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    /// The function that `holder` is the body holder of: the holder itself, or for an arrow
    /// function written with braces, the function around it.
    fn function_of<'t>(holder: &'t SyntaxNode, owner: Option<&'t SyntaxNode>) -> Option<&'t SyntaxNode> {
        if holder.kind == "arrowFunctionBody" {
            owner
        } else {
            FUNCTIONS.contains(&holder.kind.as_str()).then_some(holder)
        }
    }

    fn collect<'t>(&self, node: &'t SyntaxNode, owner: Option<&'t SyntaxNode>, matches: &mut Vec<RuleMatch>) {
        let owner = if FUNCTIONS.contains(&node.kind.as_str()) { Some(node) } else { owner };
        if is_empty(node)
            && let Some(function) = Self::function_of(node, owner)
            && !(function.kind == "constructorDeclaration" && declares_property(function))
        {
            matches.push(RuleMatch::at(function.span, self.message.clone()));
        }
        for child in &node.children {
            self.collect(child, owner, matches);
        }
    }
}

impl RuleCheck for EmptyFunctionCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, None, &mut matches);
        matches
    }
}
