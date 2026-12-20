//! The check of a `catch` clause that drops its error and returns a default value.

use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, leaf_text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const CATCH: &str = "catchProduction";
const IDENTIFIER: &str = "Identifier";
const RETURN: &str = "returnStatement";
const THROW: &str = "throwStatement";
const VALUE: &str = "expressionSequence";
/// Nested functions and classes: their returns and throws belong to them.
const NESTED: [&str; 10] = [
    "functionDeclaration",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "methodDefinition",
    "propertyAssignment",
    "propertyMemberDeclaration",
    "constructorDeclaration",
    "getAccessor",
    "setAccessor",
    "classDeclaration",
];

/// Reports a `catch` that neither rethrows nor uses the caught error and returns a value, so the
/// failure turns into a default result nobody can tell from a real one. An empty `catch` is left
/// to the rule of empty blocks.
#[derive(Debug, Clone)]
pub struct SwallowedErrorCheck {
    message: String,
}

impl SwallowedErrorCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// Whether the tree below `node` holds a node of `kind`, outside nested functions and classes.
fn holds_own(node: &SyntaxNode, kind: &str, accepts: &impl Fn(&SyntaxNode) -> bool) -> bool {
    node.children.iter().any(|child| {
        if NESTED.contains(&child.kind.as_str()) {
            return false;
        }
        (child.kind == kind && accepts(child)) || holds_own(child, kind, accepts)
    })
}

/// Whether any identifier of `node`, nested functions included, is one of `names`.
fn mentions(node: &SyntaxNode, names: &[String]) -> bool {
    if node.kind == IDENTIFIER {
        return names.iter().any(|name| name == leaf_text(node));
    }
    node.children.iter().any(|child| mentions(child, names))
}

/// The names the catch parameter declares, none when the clause has no parameter.
fn caught_names(clause: &SyntaxNode) -> Vec<String> {
    let mut names = Vec::new();
    for child in clause.children.iter().filter(|child| child.kind != "block") {
        collect(child, &mut names);
    }
    names
}

fn collect(node: &SyntaxNode, names: &mut Vec<String>) {
    if node.kind == IDENTIFIER {
        names.push(leaf_text(node).to_owned());
    }
    for child in &node.children {
        collect(child, names);
    }
}

fn swallows(clause: &SyntaxNode) -> bool {
    let Some(block) = clause.children.iter().find(|child| child.kind == "block") else {
        return false;
    };
    let returns_value = holds_own(block, RETURN, &|statement| {
        statement.children.iter().any(|child| child.kind == VALUE)
    });
    returns_value && !holds_own(block, THROW, &|_| true) && !mentions(block, &caught_names(clause))
}

impl RuleCheck for SwallowedErrorCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == CATCH)
            .into_iter()
            .filter(|visit| swallows(visit.node))
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}
