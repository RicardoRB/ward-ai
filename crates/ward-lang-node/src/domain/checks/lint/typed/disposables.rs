//! The typed check of disposable values kept in a variable declared without `using`.

use super::{EXPRESSION, TypedFind, type_of};
use crate::domain::checks::lint::text::{is_token, nodes_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::rule::RuleMatch;

const DISPOSABLES: [&str; 2] = ["Disposable", "AsyncDisposable"];

/// Reports a `const` or `let` initialised with a call or `new` whose type is `Disposable` or
/// `AsyncDisposable`, or implements one of them: the value is never disposed.
#[derive(Debug, Clone)]
pub struct UseDisposablesCheck {
    message: String,
}

impl UseDisposablesCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn is_creation(node: &SyntaxNode) -> bool {
    node.kind == EXPRESSION
        && (is_token(node.children.first(), "new") || node.children.last().is_some_and(|last| last.kind == "arguments"))
}

fn is_disposable(types: &UnitTypeFacts, value: &SyntaxNode) -> bool {
    type_of(types, value).is_some_and(|ty| ty.array_depth == 0 && DISPOSABLES.contains(&ty.name.as_str()))
        || types.members_of(&value.span).is_some_and(|members| {
            members.ancestors.iter().any(|ancestor| DISPOSABLES.contains(&ancestor.name.as_str()))
        })
}

impl TypedFind for UseDisposablesCheck {
    fn kinds(&self) -> Vec<FactKind> {
        vec![FactKind::Type, FactKind::Members]
    }

    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        nodes_of(root, "variableStatement")
            .into_iter()
            .filter(|statement| {
                statement.children.iter().any(|child| child.kind == "varModifier" && (is_token(child.children.first(), "const") || is_token(child.children.first(), "let")))
            })
            .flat_map(|statement| nodes_of(statement, "variableDeclaration"))
            .filter_map(|declaration| declaration.children.last())
            .filter(|value| is_creation(value) && is_disposable(types, value))
            .map(|value| RuleMatch::at(value.span, self.message.clone()))
            .collect()
    }
}
