//! The typed check of `return` in async functions: a promise returned without `await` inside a
//! `try`, and an `await` of a returned value outside of one.

use super::{EXPRESSION, SEQUENCE, TypedFind, is_promise, type_of};
use crate::domain::checks::lint::text::{children_of, has_token, is_token};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::rule::RuleMatch;

/// Where a node is: in an async function, and in a `try` that needs awaited returns.
#[derive(Clone, Copy)]
struct Scope {
    active: bool,
    protected: bool,
}

/// Reports `return promise` inside the `try` of an async function, which skips the `catch` and
/// `finally`, and `return await value` where no `try` needs it.
#[derive(Debug, Clone)]
pub struct ReturnAwaitCheck {
    in_try_message: String,
    outside_message: String,
}

impl ReturnAwaitCheck {
    /// The check with the message of each of its two reports.
    #[must_use]
    pub const fn new(in_try_message: String, outside_message: String) -> Self {
        Self { in_try_message, outside_message }
    }

    fn visit(&self, node: &SyntaxNode, scope: Scope, types: &UnitTypeFacts, found: &mut Vec<RuleMatch>) {
        for child in &node.children {
            self.visit_child(child, scope, types, found);
        }
    }

    fn visit_child(&self, node: &SyntaxNode, scope: Scope, types: &UnitTypeFacts, found: &mut Vec<RuleMatch>) {
        match node.kind.as_str() {
            "functionDeclaration" | "anonymousFunction" | "arrowFunctionDeclaration" | "propertyMemberDeclaration" => {
                self.visit(node, Scope { active: is_async(node), protected: false }, types, found);
            }
            "tryStatement" => self.attempt(node, scope, types, found),
            "returnStatement" => {
                if scope.active {
                    self.returned(node, scope.protected, types, found);
                }
                self.visit(node, scope, types, found);
            }
            _ => self.visit(node, scope, types, found),
        }
    }

    fn attempt(&self, node: &SyntaxNode, scope: Scope, types: &UnitTypeFacts, found: &mut Vec<RuleMatch>) {
        let has_finally = !children_of(node, "finallyProduction").is_empty();
        for child in &node.children {
            let protected = match child.kind.as_str() {
                "block" => true,
                "catchProduction" => has_finally || scope.protected,
                _ => scope.protected,
            };
            self.visit_child(child, Scope { protected, ..scope }, types, found);
        }
    }

    fn returned(&self, statement: &SyntaxNode, protected: bool, types: &UnitTypeFacts, found: &mut Vec<RuleMatch>) {
        let Some(value) = children_of(statement, SEQUENCE).first().and_then(|sequence| match sequence.children.as_slice() {
            [only] => Some(only),
            _ => None,
        }) else {
            return;
        };
        let operand = match value.children.as_slice() {
            [keyword, operand] if is_token(Some(keyword), "await") => Some(operand),
            _ => None,
        };
        let awaited = operand.is_some();
        if operand.is_some_and(|operand| type_of(types, operand).is_some_and(is_promise)) && !protected {
            found.push(RuleMatch::at(value.span, self.outside_message.clone()));
        } else if !awaited && protected && value.kind == EXPRESSION && type_of(types, value).is_some_and(is_promise) {
            found.push(RuleMatch::at(value.span, self.in_try_message.clone()));
        }
    }
}

/// Whether a function node, or the member that holds it, is async.
fn is_async(node: &SyntaxNode) -> bool {
    has_token(node, "async")
        || node.children.iter().any(|child| matches!(child.kind.as_str(), "propertyMemberBase" | "arrowFunctionDeclaration") && has_token(child, "async"))
}

impl TypedFind for ReturnAwaitCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        self.visit(root, Scope { active: false, protected: false }, types, &mut found);
        found
    }
}
