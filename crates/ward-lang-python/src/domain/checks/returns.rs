//! Statements after a jump, and functions that return a value on some paths only.
use super::helpers::{defined_name, is_token, of_kinds};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use std::collections::BTreeSet;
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
const EXIT_CALLS: &[&str] =
    &["sys.exit", "os._exit", "exit", "quit", "abort", "flask.abort", "assert_never", "typing.assert_never"];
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

fn while_ends(node: &SyntaxNode, calls: &Calls) -> bool {
    let condition = node.children.iter().find(|c| c.kind == "namedexpr_test");
    let blocks = children_of(node, "block");
    let always_true = condition.is_some_and(|c| matches!(only_text(c).as_str(), "True" | "1"));
    let exits_early = blocks.first().is_some_and(|b| has_break(b));
    let else_ends = blocks.get(1).is_some_and(|b| ends_in_return(b, calls));
    (always_true && !exits_early) || else_ends
}

/// The calls that never return: the known ones and those that the file declares.
type Calls = BTreeSet<String>;

fn ends_in_return(block: &SyntaxNode, calls: &Calls) -> bool {
    any_ends(&statement_leaves(block), false, calls)
}

fn any_ends(statements: &[&SyntaxNode], return_after: bool, calls: &Calls) -> bool {
    statements.iter().enumerate().any(|(at, statement)| {
        let later = return_after || statements[at + 1..].iter().any(|s| s.kind == "return_stmt");
        ends(statement, later, calls)
    })
}

fn ends(node: &SyntaxNode, return_after: bool, calls: &Calls) -> bool {
    if is_scope(node) {
        return false;
    }
    match node.kind.as_str() {
        "return_stmt" | "raise_stmt" => true,
        "assert_stmt" => asserts_false(node),
        "if_stmt" => if_ends(node, return_after, calls),
        "while_stmt" => while_ends(node, calls),
        "try_stmt" => try_ends(node, calls),
        _ => calls_exit(node, calls) || node.children.iter().any(|c| ends(c, false, calls)),
    }
}

fn asserts_false(node: &SyntaxNode) -> bool {
    let tokens = leaves(node);
    tokens.len() > 1 && matches!(text(tokens[1]).as_str(), "False" | "0")
}

fn if_ends(node: &SyntaxNode, return_after: bool, calls: &Calls) -> bool {
    let blocks = children_of(node, "block");
    if has_token(node, "else") {
        blocks.iter().all(|b| ends_in_return(b, calls))
    } else {
        return_after && blocks.iter().any(|b| ends_in_return(b, calls))
    }
}

fn try_ends(node: &SyntaxNode, calls: &Calls) -> bool {
    let handlers = children_of(node, "except_clause").len();
    let blocks = children_of(node, "block");
    let body_ends = blocks.first().is_some_and(|b| ends_in_return(b, calls));
    // The `else` block runs when the body completes, so it ends the try like the body does.
    let else_ends = has_token(node, "else")
        && blocks
            .get(handlers + 1)
            .is_some_and(|b| ends_in_return(b, calls));
    let handler_blocks: Vec<&&SyntaxNode> = blocks.iter().skip(1).take(handlers).collect();
    // a `try` with only a `finally` has no handler to leave the body early
    (body_ends || else_ends)
        && handler_blocks.len() == handlers
        && handler_blocks.iter().all(|b| ends_in_return(b, calls))
}

fn calls_exit(node: &SyntaxNode, calls: &Calls) -> bool {
    let head: String = leaves(node)
        .into_iter()
        .take(CALL_HEAD_TOKENS)
        .map(text)
        .collect();
    let known = EXIT_CALLS.iter().copied().chain(calls.iter().map(String::as_str));
    known.into_iter().any(|call| head.starts_with(&format!("{call}(")))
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

fn inconsistent(function: &SyntaxNode, calls: &Calls) -> bool {
    let Some(body) = function.children.iter().find(|c| c.kind == "block") else {
        return false;
    };
    let mut returns = Vec::new();
    collect_returns(body, &mut returns);
    let explicit = returns
        .iter()
        .filter(|r| r.children.iter().any(|c| !c.children.is_empty()))
        .count();
    explicit != 0 && (explicit != returns.len() || !ends_in_return(body, calls))
}

/// The calls of the file that never return: its functions and methods that are annotated
/// `NoReturn` or `Never`, and `error` and `exit` of the argument parsers it builds.
struct Declared {
    anywhere: Calls,
    /// The methods of each class, which its own methods call on `self` or `cls`.
    members: Vec<(usize, String)>,
}

impl Declared {
    fn seen_from(&self, ancestors: &[&SyntaxNode]) -> Calls {
        let mut calls = self.anywhere.clone();
        let class = ancestors.iter().rev().find(|a| a.kind == "classdef").map(|c| c.span.start_offset());
        for (_, name) in self.members.iter().filter(|(at, _)| Some(*at) == class) {
            calls.extend([format!("self.{name}"), format!("cls.{name}")]);
        }
        calls
    }
}

fn declared_exits(root: &SyntaxNode) -> Declared {
    let mut declared = Declared { anywhere: parser_exits(root), members: Vec::new() };
    for visit in of_kinds(root, &["funcdef"]).into_iter().filter(|v| never_returns(v.node)) {
        let Some(name) = defined_name(visit.node) else { continue };
        let owner = visit.ancestors.iter().rev().find(|a| matches!(a.kind.as_str(), "classdef" | "funcdef"));
        match owner.filter(|o| o.kind == "classdef") {
            Some(class) => {
                declared.anywhere.extend(defined_name(class).map(|class| format!("{class}.{name}")));
                declared.members.push((class.span.start_offset(), name));
            }
            None => drop(declared.anywhere.insert(name)),
        }
    }
    declared
}

fn never_returns(function: &SyntaxNode) -> bool {
    let pairs = function.children.windows(2);
    let mut returned = pairs.filter(|pair| text(&pair[0]) == "->").map(|pair| text(&pair[1]));
    returned.any(|written| {
        let name = written.trim_matches(['"', '\'']).rsplit('.').next().unwrap_or_default();
        matches!(name, "NoReturn" | "Never")
    })
}

fn parser_exits(root: &SyntaxNode) -> Calls {
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter_map(|visit| {
            let [target, equals, value] = visit.node.children.as_slice() else { return None };
            let value = text(value);
            let built = value.starts_with("argparse.ArgumentParser(") || value.starts_with("ArgumentParser(");
            (text(equals) == "=" && built).then(|| text(target))
        })
        .flat_map(|parser| [format!("{parser}.error"), format!("{parser}.exit")])
        .collect()
}

/// A function that returns a value on some paths and falls off the end on others.
#[must_use]
pub fn inconsistent_return_statements(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let declared = declared_exits(root);
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| inconsistent(v.node, &declared.seen_from(&v.ancestors)))
        .map(|v| Hit::at(v.node.span))
        .collect()
}
