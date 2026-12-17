//! Statements after a jump, and functions that return a value on some paths only.
use super::helpers::{is_token, of_kinds};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

const SEQUENCES: &[&str] = &["file_input", "block", "stmt", "simple_stmts"];
const WRAPPERS: &[&str] = &[
    "simple_stmt",
    "small_stmt",
    "flow_stmt",
    "import_stmt",
    "compound_stmt",
    "async_stmt",
];
const SCOPES: &[&str] = &["funcdef", "classdef", "lambdef", "lambdef_nocond"];
// `abort` is the Flask and Werkzeug helper that always raises an HTTP exception.
const EXIT_CALLS: &[&str] = &["sys.exit", "os._exit", "exit", "quit", "abort", "flask.abort"];
const CALL_HEAD_TOKENS: usize = 4;

/// The statements of a node, seen through the wrapper nodes of the grammar.
#[must_use]
pub fn statement_leaves(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect(node, &mut found);
    found
}

fn collect<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    let parts: Vec<&SyntaxNode> = node
        .children
        .iter()
        .filter(|c| !c.children.is_empty())
        .collect();
    if SEQUENCES.contains(&node.kind.as_str()) {
        for part in parts {
            collect(part, found);
        }
    } else if WRAPPERS.contains(&node.kind.as_str()) && parts.len() == 1 {
        collect(parts[0], found);
    } else {
        found.push(node);
    }
}

// ---- unreachable-statement ----

fn next_reported(statements: &[&SyntaxNode], next: usize) -> usize {
    if next < statements.len() && statements[next].kind == "yield_stmt" {
        return (next + 1).min(statements.len());
    }
    next
}

fn after_jumps(statements: &[&SyntaxNode], found: &mut Vec<Hit>) {
    for (at, statement) in statements.iter().enumerate() {
        let jump = matches!(
            statement.kind.as_str(),
            "return_stmt" | "raise_stmt" | "break_stmt" | "continue_stmt"
        );
        let next = next_reported(statements, at + 1);
        if jump && next < statements.len() {
            found.push(Hit::at(statements[next].span));
        }
    }
}

/// A statement right after a `return`, `raise`, `break` or `continue`.
#[must_use]
pub fn unreachable_statement(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["file_input", "block"]) {
        after_jumps(&statement_leaves(visit.node), &mut found);
    }
    found
}

// ---- inconsistent-return-statements ----

fn children_of<'t>(node: &'t SyntaxNode, kind: &str) -> Vec<&'t SyntaxNode> {
    node.children.iter().filter(|c| c.kind == kind).collect()
}

fn has_token(node: &SyntaxNode, word: &str) -> bool {
    node.children.iter().any(|c| is_token(c, word))
}

fn is_scope(node: &SyntaxNode) -> bool {
    SCOPES.contains(&node.kind.as_str())
}

fn only_text(node: &SyntaxNode) -> String {
    let tokens = leaves(node);
    if tokens.len() == 1 {
        text(tokens[0])
    } else {
        String::new()
    }
}

fn has_break(node: &SyntaxNode) -> bool {
    if is_scope(node) || matches!(node.kind.as_str(), "for_stmt" | "while_stmt") {
        return false;
    }
    node.kind == "break_stmt" || node.children.iter().any(has_break)
}

fn while_ends(node: &SyntaxNode) -> bool {
    let condition = node.children.iter().find(|c| c.kind == "namedexpr_test");
    let blocks = children_of(node, "block");
    let always_true = condition.is_some_and(|c| matches!(only_text(c).as_str(), "True" | "1"));
    let exits_early = blocks.first().is_some_and(|b| has_break(b));
    let else_ends = blocks.get(1).is_some_and(|b| ends_in_return(b));
    (always_true && !exits_early) || else_ends
}

fn ends_in_return(block: &SyntaxNode) -> bool {
    any_ends(&statement_leaves(block), false)
}

fn any_ends(statements: &[&SyntaxNode], return_after: bool) -> bool {
    statements.iter().enumerate().any(|(at, statement)| {
        let later = return_after || statements[at + 1..].iter().any(|s| s.kind == "return_stmt");
        ends(statement, later)
    })
}

fn ends(node: &SyntaxNode, return_after: bool) -> bool {
    if is_scope(node) {
        return false;
    }
    match node.kind.as_str() {
        "return_stmt" | "raise_stmt" => true,
        "assert_stmt" => asserts_false(node),
        "if_stmt" => if_ends(node, return_after),
        "while_stmt" => while_ends(node),
        "try_stmt" => try_ends(node),
        _ => calls_exit(node) || node.children.iter().any(|c| ends(c, false)),
    }
}

fn asserts_false(node: &SyntaxNode) -> bool {
    let tokens = leaves(node);
    tokens.len() > 1 && matches!(text(tokens[1]).as_str(), "False" | "0")
}

fn if_ends(node: &SyntaxNode, return_after: bool) -> bool {
    let blocks = children_of(node, "block");
    if has_token(node, "else") {
        blocks.iter().all(|b| ends_in_return(b))
    } else {
        return_after && blocks.iter().any(|b| ends_in_return(b))
    }
}

fn try_ends(node: &SyntaxNode) -> bool {
    let handlers = children_of(node, "except_clause").len();
    let blocks = children_of(node, "block");
    let body_ends = blocks.first().is_some_and(|b| ends_in_return(b));
    // The `else` block runs when the body completes, so it ends the try like the body does.
    let else_ends = has_token(node, "else")
        && blocks
            .get(handlers + 1)
            .is_some_and(|b| ends_in_return(b));
    let handler_blocks: Vec<&&SyntaxNode> = blocks.iter().skip(1).take(handlers).collect();
    // a `try` with only a `finally` has no handler to leave the body early
    (body_ends || else_ends)
        && handler_blocks.len() == handlers
        && handler_blocks.iter().all(|b| ends_in_return(b))
}

fn calls_exit(node: &SyntaxNode) -> bool {
    let head: String = leaves(node)
        .into_iter()
        .take(CALL_HEAD_TOKENS)
        .map(text)
        .collect();
    EXIT_CALLS
        .iter()
        .any(|call| head.starts_with(&format!("{call}(")))
}

fn collect_returns<'t>(node: &'t SyntaxNode, returns: &mut Vec<&'t SyntaxNode>) {
    if is_scope(node) {
        return;
    }
    if node.kind == "return_stmt" {
        returns.push(node);
    }
    for child in &node.children {
        collect_returns(child, returns);
    }
}

fn inconsistent(function: &SyntaxNode) -> bool {
    let Some(body) = function.children.iter().find(|c| c.kind == "block") else {
        return false;
    };
    let mut returns = Vec::new();
    collect_returns(body, &mut returns);
    let explicit = returns
        .iter()
        .filter(|r| r.children.iter().any(|c| !c.children.is_empty()))
        .count();
    explicit != 0 && (explicit != returns.len() || !ends_in_return(body))
}

/// A function that returns a value on some paths and falls off the end on others.
#[must_use]
pub fn inconsistent_return_statements(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| inconsistent(v.node))
        .map(|v| Hit::at(v.node.span))
        .collect()
}
