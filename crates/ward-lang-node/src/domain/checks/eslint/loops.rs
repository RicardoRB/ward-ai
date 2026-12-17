//! The eslint checks of loops: an await in a loop body and a loop that cannot run twice.

use super::tree::{NESTED_BODIES, child_of};
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const LOOP: &str = "iterationStatement";
const STATEMENT: &str = "statement";
const SINGLE: &str = "singleExpression";

fn has_token(node: &SyntaxNode, token: &str) -> bool {
    node.children.iter().any(|child| child.kind == token)
}

/// Whether child `index` of the loop runs once for each iteration: a `for-of` or `for-in` loop
/// evaluates its iterated value once, and a `for` loop its initializer once.
fn repeats(node: &SyntaxNode, index: usize) -> bool {
    if has_token(node, "'of'") || has_token(node, "'in'") {
        return index + 1 == node.children.len();
    }
    if has_token(node, "'for'") {
        return node
            .children
            .iter()
            .position(|child| child.kind == "';'")
            .is_some_and(|semicolon| index > semicolon);
    }
    true
}

/// Reports an `await` that a loop runs for each iteration, like ESLint `no-await-in-loop`. An
/// `await` in a function inside the loop belongs to that function, and the iterated value of a
/// `for-of` loop is evaluated once.
#[derive(Debug, Clone)]
pub struct AwaitInLoopCheck {
    message: String,
    certainty: Certainty,
}

impl AwaitInLoopCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String, certainty: Certainty) -> Self {
        Self { message, certainty }
    }

    fn collect(&self, node: &SyntaxNode, in_loop: bool, matches: &mut Vec<RuleMatch>) {
        let awaiting = node.kind == SINGLE
            && node.children.first().is_some_and(|first| first.kind == "'await'");
        if in_loop && awaiting {
            matches.push(RuleMatch::at(node.span, self.message.clone()).with_certainty(self.certainty));
        }
        let nested = NESTED_BODIES.contains(&node.kind.as_str());
        for (index, child) in node.children.iter().enumerate() {
            let inside = if nested {
                false
            } else {
                in_loop || (node.kind == LOOP && repeats(node, index))
            };
            self.collect(child, inside, matches);
        }
    }
}

impl RuleCheck for AwaitInLoopCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, false, &mut matches);
        matches
    }
}

/// The statements that stand directly in the body of `loop_node`.
fn body_statements(loop_node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(body) = child_of(loop_node, STATEMENT) else {
        return Vec::new();
    };
    match child_of(body, "block").and_then(|block| child_of(block, "statementList")) {
        Some(list) => list
            .children
            .iter()
            .filter(|statement| statement.kind == STATEMENT)
            .collect(),
        None => vec![body],
    }
}

fn leaves_loop(statement: &SyntaxNode) -> bool {
    statement.children.first().is_some_and(|first| {
        matches!(
            first.kind.as_str(),
            "breakStatement" | "returnStatement" | "throwStatement"
        )
    })
}

/// Whether a `continue` can send the loop to its next iteration, ignoring nested functions.
fn continues(node: &SyntaxNode) -> bool {
    node.kind == "continueStatement"
        || (!NESTED_BODIES.contains(&node.kind.as_str()) && node.children.iter().any(continues))
}

/// Reports a loop whose body always ends in `break`, `return` or `throw` before a second
/// iteration can start, like ESLint `no-unreachable-loop`. A `continue` anywhere in the body, or a
/// loop that only leaves inside a condition, is not reported.
#[derive(Debug, Clone)]
pub struct UnreachableLoopCheck {
    message: String,
}

impl UnreachableLoopCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind == LOOP {
            let statements = body_statements(node);
            if statements.iter().any(|statement| leaves_loop(statement))
                && !statements.iter().any(|statement| continues(statement))
            {
                matches.push(RuleMatch::at(node.span, self.message.clone()));
            }
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }
}

impl RuleCheck for UnreachableLoopCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}
