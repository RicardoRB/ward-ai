//! The eslint checks of caught and rejected errors: a reassigned catch parameter and a
//! `Promise.reject` reason that could not be an Error.

use super::tree::{SINGLE, child_of, leaf_text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const CATCH: &str = "catchProduction";
const CATCH_IDENTIFIERS: [&str; 2] = ["identifier", "assignable"];
const WRITES: [&str; 4] = ["'='", "assignmentOperator", "'++'", "'--'"];
const DECLARATION_LIST: &str = "variableDeclarationList";

/// Reports an assignment or increment of a catch clause's own parameter, like ESLint
/// `no-ex-assign`. A nested catch that declares the same name has its own parameter, so its body
/// is not searched.
#[derive(Debug, Clone)]
pub struct CatchParameterAssignCheck {
    message: String,
}

impl CatchParameterAssignCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind == CATCH
            && let Some(name) = Self::parameter(node)
        {
            for block in node.children.iter().filter(|child| child.kind == "block") {
                self.writes_in(block, &name, matches);
            }
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }

    /// The name of the catch parameter, when the clause declares one.
    fn parameter(clause: &SyntaxNode) -> Option<String> {
        clause
            .children
            .iter()
            .find(|child| CATCH_IDENTIFIERS.contains(&child.kind.as_str()))
            .map(leaf_text)
    }

    fn writes_in(&self, node: &SyntaxNode, name: &str, matches: &mut Vec<RuleMatch>) {
        if node.kind == CATCH {
            return;
        }
        if node.kind == SINGLE && Self::writes_name(node, name) {
            matches.push(RuleMatch::at(node.span, self.message.clone()));
        }
        if node.kind == "variableStatement" && Self::is_keywordless(node) {
            matches.extend(
                node.children
                    .iter()
                    .filter(|child| child.kind == DECLARATION_LIST)
                    .flat_map(|list| list.children.iter())
                    .filter(|child| {
                        child.kind == "variableDeclaration" && Self::writes_name(child, name)
                    })
                    .map(|child| RuleMatch::at(child.span, self.message.clone())),
            );
        }
        for child in &node.children {
            self.writes_in(child, name, matches);
        }
    }

    /// The TypeScript grammar reads a bare `e = 1;` as a variable statement without a keyword; a
    /// real declaration always has one.
    fn is_keywordless(statement: &SyntaxNode) -> bool {
        child_of(statement, "varModifier").is_none()
    }

    /// A write whose target is the name: its first child is the name, and a write token follows.
    fn writes_name(node: &SyntaxNode, name: &str) -> bool {
        node.children
            .first()
            .is_some_and(|first| leaf_text(first) == name)
            && node
                .children
                .iter()
                .any(|child| WRITES.contains(&child.kind.as_str()))
    }
}

impl RuleCheck for CatchParameterAssignCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}

const CALL_ARGUMENTS: &str = "arguments";
const ARGUMENT: &str = "argument";
const ARGUMENT_LIST: &str = "argumentList";
const CALL_SIZE: usize = 2;
const CALLEE_PARTS: usize = 3;
const PARENTHESIZED_PARTS: usize = 3;
const CONDITIONAL_SIZE: usize = 5;
const PREFIXES: [&str; 3] = ["await", "yield", "new"];
const MEMBERS: [&str; 3] = [".", "[", "?."];

/// Reports a `Promise.reject` call whose reason could not be an Error, like ESLint
/// `prefer-promise-reject-errors`. A call with no reason is allowed when empty rejects are.
#[derive(Debug, Clone)]
pub struct PromiseRejectCheck {
    allow_empty_reject: bool,
    message: String,
}

impl PromiseRejectCheck {
    /// The check, with whether a call with no reason is allowed.
    #[must_use]
    pub const fn new(allow_empty_reject: bool, message: String) -> Self {
        Self {
            allow_empty_reject,
            message,
        }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind == SINGLE && is_reject_call(node) && self.unsafe_reason(node) {
            matches.push(RuleMatch::at(node.span, self.message.clone()));
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }

    /// Whether the call has no reason when empty is not allowed, or a reason that is not an Error.
    fn unsafe_reason(&self, call: &SyntaxNode) -> bool {
        match first_argument(&call.children[1]) {
            None => !self.allow_empty_reject,
            Some(reason) => leaf_text(reason) == "undefined" || !could_be_error(reason),
        }
    }
}

impl RuleCheck for PromiseRejectCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}

fn is_reject_call(call: &SyntaxNode) -> bool {
    let children = &call.children;
    children.len() == CALL_SIZE
        && children[1].kind == CALL_ARGUMENTS
        && is_promise_reject(&children[0])
}

fn is_promise_reject(callee: &SyntaxNode) -> bool {
    let parts = &callee.children;
    parts.len() == CALLEE_PARTS
        && leaf_text(&parts[1]) == "."
        && leaf_text(&parts[0]) == "Promise"
        && leaf_text(&parts[2]) == "reject"
}

/// The items of call arguments, whether they hold them directly or in an argument list.
pub(super) fn argument_items(arguments: &SyntaxNode) -> Vec<&SyntaxNode> {
    arguments
        .children
        .iter()
        .flat_map(|child| {
            if child.kind == ARGUMENT_LIST {
                child.children.iter().collect::<Vec<_>>()
            } else {
                vec![child]
            }
        })
        .collect()
}

/// The first argument, whether the arguments hold them directly or in an argument list.
fn first_argument(arguments: &SyntaxNode) -> Option<&SyntaxNode> {
    argument_items(arguments)
        .into_iter()
        .find(|item| item.kind == ARGUMENT)
        .and_then(|argument| child_of(argument, SINGLE))
}

/// The port of ESLint `couldBeError` to the expression tree.
fn could_be_error(expression: &SyntaxNode) -> bool {
    let children = &expression.children;
    match children.len() {
        0 => false,
        1 => {
            let child = &children[0];
            if child.kind == SINGLE {
                could_be_error(child)
            } else {
                child.kind == "identifier" || child.kind == "identifierName"
            }
        }
        _ if is_wrapped(children) => last_single(&children[1]),
        _ => {
            (children[0].children.is_empty()
                && PREFIXES.contains(&leaf_text(&children[0]).as_str()))
                || operator(children)
        }
    }
}

fn is_wrapped(children: &[SyntaxNode]) -> bool {
    children.len() == PARENTHESIZED_PARTS
        && leaf_text(&children[0]) == "("
        && leaf_text(&children[2]) == ")"
}

/// A parenthesized sequence is an error when its last expression is one.
fn last_single(sequence: &SyntaxNode) -> bool {
    sequence
        .children
        .iter()
        .rfind(|child| child.kind == SINGLE)
        .is_some_and(could_be_error)
}

fn operator(children: &[SyntaxNode]) -> bool {
    if children.len() == CALL_SIZE {
        let second = &children[1];
        return second.kind == CALL_ARGUMENTS
            || second.kind == "templateStringLiteral"
            || leaf_text(second) == "?.";
    }
    let op = leaf_text(&children[1]);
    if children.len() == CONDITIONAL_SIZE && op == "?" {
        return could_be_error(&children[2]) || could_be_error(&children[4]);
    }
    MEMBERS.contains(&op.as_str()) || assigned_or_logical(&op, children)
}

/// An assignment or a logical operator: the value it yields is the right side, or either side.
fn assigned_or_logical(op: &str, children: &[SyntaxNode]) -> bool {
    match op {
        "=" | "&&=" | "&&" => could_be_error(&children[2]),
        "||=" | "??=" | "||" | "??" => could_be_error(&children[0]) || could_be_error(&children[2]),
        _ => false,
    }
}
