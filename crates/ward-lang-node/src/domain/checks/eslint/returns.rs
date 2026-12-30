//! The eslint checks of the values a function returns: mixed returns and promise executors.

use super::super::union_types::union_members;
use super::functions::returns_in;
use super::tree::{NESTED_BODIES, arguments_of, child_of, has_child, is_arrow, leaf_text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const VALUE: &str = "expressionSequence";

/// Whether a member of the union `ty` is `void`.
pub(crate) fn has_void(ty: &SyntaxNode) -> bool {
    union_members(ty).into_iter().any(|member| leaf_text(member) == "void")
}

/// Whether `ty` is `Promise<T>` with a `void` among the members of `T`.
pub(crate) fn is_promise_of_void(ty: &SyntaxNode) -> bool {
    ty.kind == "typeReference"
        && child_of(ty, "typeName").is_some_and(|name| leaf_text(name) == "Promise")
        && child_of(ty, "typeGeneric")
            .and_then(|generic| child_of(generic, "typeArgumentList"))
            .and_then(|list| child_of(list, "typeArgument"))
            .and_then(|argument| child_of(argument, "type_"))
            .is_some_and(has_void)
}

/// Whether the function declares a result that a `return` with no value gives: `void`, or a
/// promise of it, alone or in a union.
fn declares_void(function: &SyntaxNode) -> bool {
    let holder = child_of(function, "callSignature").unwrap_or(function);
    child_of(holder, "typeAnnotation")
        .and_then(|annotation| child_of(annotation, "type_"))
        .is_some_and(|ty| has_void(ty) || union_members(ty).into_iter().any(is_promise_of_void))
}

/// Reports a `return` that disagrees with the first `return` of its function about carrying a
/// value, like the explicit part of ESLint `consistent-return`. A function that falls off its end
/// is not reported.
#[derive(Debug, Clone)]
pub struct ConsistentReturnCheck {
    message: String,
}

impl ConsistentReturnCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind != "classDeclaration" && NESTED_BODIES.contains(&node.kind.as_str()) {
            let mut returns = Vec::new();
            returns_in(&node.children, &mut returns);
            if declares_void(node) {
                returns.retain(|statement| has_child(statement, VALUE));
            }
            if let Some(first) = returns.first() {
                let valued = has_child(first, VALUE);
                matches.extend(
                    returns
                        .iter()
                        .filter(|statement| has_child(statement, VALUE) != valued)
                        .map(|statement| RuleMatch::at(statement.span, self.message.clone())),
                );
            }
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }
}

impl RuleCheck for ConsistentReturnCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}

/// The function written as the first argument of `new Promise(...)`.
fn executor(creation: &SyntaxNode) -> Option<&SyntaxNode> {
    let named = creation.children.get(1).is_some_and(|callee| leaf_text(callee) == "Promise");
    if !named || creation.children.first().is_none_or(|first| first.kind != "'new'") {
        return None;
    }
    let arguments = arguments_of(child_of(creation, "arguments")?);
    child_of(child_of(arguments.first()?, "singleExpression")?, "anonymousFunction")
}

/// Reports a value that a promise executor returns, like ESLint `no-promise-executor-return`: the
/// body of an arrow function written as an expression, or a `return` with a value.
#[derive(Debug, Clone)]
pub struct PromiseExecutorReturnCheck {
    message: String,
}

impl PromiseExecutorReturnCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn report(&self, function: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let owner = child_of(function, "arrowFunctionDeclaration").unwrap_or(function);
        let body = is_arrow(function).then(|| child_of(owner, "arrowFunctionBody")).flatten();
        if let Some(expression) = body.and_then(|body| child_of(body, "singleExpression")) {
            matches.push(RuleMatch::at(expression.span, self.message.clone()));
            return;
        }
        let mut returns = Vec::new();
        returns_in(&owner.children, &mut returns);
        matches.extend(
            returns
                .into_iter()
                .filter(|statement| has_child(statement, VALUE))
                .map(|statement| RuleMatch::at(statement.span, self.message.clone())),
        );
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind == "singleExpression"
            && let Some(function) = executor(node)
        {
            self.report(function, matches);
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }
}

impl RuleCheck for PromiseExecutorReturnCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}
