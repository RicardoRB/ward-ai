//! The eslint checks of the values a function returns: mixed returns and promise executors.

use super::functions::returns_in;
use super::tree::{NESTED_BODIES, arguments_of, child_of, has_child, is_arrow, leaf_text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const VALUE: &str = "expressionSequence";

/// The return types that take a `return` with no value: it gives the function's declared result.
const VOID_RESULTS: [&str; 2] = ["void", "Promise<void>"];

/// Whether the function declares that it returns nothing, alone or in a union.
fn declares_void(function: &SyntaxNode) -> bool {
    let holder = child_of(function, "callSignature").unwrap_or(function);
    child_of(holder, "typeAnnotation").is_some_and(|annotation| {
        let text: String = leaf_text(annotation).chars().filter(|c| !c.is_whitespace()).collect();
        text.trim_start_matches(':').split('|').any(|part| VOID_RESULTS.contains(&part))
    })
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
