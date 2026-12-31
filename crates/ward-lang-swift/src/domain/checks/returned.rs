//! Statements whose value is returned without `return`, and the rules that read them.
use super::trees::{child, children, compact, descendants, leaves, token};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// `swift-discarded-notification-center-observer`: a call of `addObserver(forName:…)` that stands
/// as a statement, so the token it returns is lost.
#[must_use]
pub fn discarded_observer(root: &SyntaxNode) -> Vec<Span> {
    let returned = implicit_returns(root);
    descendants(root, "statement")
        .into_iter()
        .filter(|statement| expression(statement).is_some_and(adds_observer))
        .filter(|statement| !returned.contains(&statement.span.start_offset()))
        .map(|statement| statement.span)
        .collect()
}

/// `swift-unhandled-throwing-task`: a `Task` that stands as a statement and whose body can throw,
/// so the error is lost with the task.
#[must_use]
pub fn unhandled_task(root: &SyntaxNode) -> Vec<Span> {
    let returned = implicit_returns(root);
    let own_result = declares_result(root);
    descendants(root, "statement")
        .into_iter()
        .filter(|statement| expression(statement).is_some_and(starts_task))
        .filter(|statement| !returned.contains(&statement.span.start_offset()))
        .filter(|statement| throws(statement, own_result) && descendants(statement, "do_statement").is_empty())
        .map(|statement| statement.span)
        .collect()
}

/// `Task { }` or `Task(…) { }`.
fn starts_task(call: &SyntaxNode) -> bool {
    let [callee, closure] = call.children.iter().as_slice() else { return false };
    let named = match callee.children.iter().as_slice() {
        [name, clause] if clause.kind == "function_call_argument_clause" => name,
        _ => callee,
    };
    closure.kind == "trailing_closure" && compact(named) == "Task"
}

/// Whether a `try` below `node` can end the task: one inside a `Result` closure is caught there.
fn throws(node: &SyntaxNode, own_result: bool) -> bool {
    if node.kind == "try_operator" {
        return node.children.len() == 1;
    }
    if !own_result && node.kind == "postfix_expression" && catches(node) {
        return false;
    }
    node.children.iter().any(|part| throws(part, own_result))
}

/// Whether the call is `Result { }` or `Result(catching:)`.
fn catches(call: &SyntaxNode) -> bool {
    let [callee, argument] = call.children.iter().as_slice() else { return false };
    let name = compact(callee);
    let name = name.strip_prefix("Swift.").unwrap_or(&name);
    if name != "Result" && !name.starts_with("Result<") {
        return false;
    }
    match argument.kind.as_str() {
        "trailing_closure" => true,
        "function_call_argument_clause" => descendants(argument, "label_identifier").first().is_some_and(|label| compact(label) == "catching"),
        _ => false,
    }
}

/// Whether the file declares a `Result` of its own.
fn declares_result(root: &SyntaxNode) -> bool {
    ["class_name", "struct_name", "enum_name", "typealias_name"]
        .iter()
        .any(|kind| descendants(root, kind).into_iter().any(|name| compact(name) == "Result"))
}

fn adds_observer(mut call: &SyntaxNode) -> bool {
    if child(call, "trailing_closure").is_some() {
        match call.children.first() {
            Some(callee) => call = callee,
            None => return false,
        }
    }
    let [callee, clause] = call.children.iter().as_slice() else { return false };
    let [_, dot, name] = callee.children.iter().as_slice() else { return false };
    clause.kind == "function_call_argument_clause"
        && token(dot) == Some(".")
        && compact(name) == "addObserver"
        && descendants(clause, "function_call_argument")
            .first()
            .is_some_and(|argument| child(argument, "label_identifier").is_some_and(|label| compact(label) == "forName"))
}

/// The expression a statement is, looked at through the wrappers that add nothing.
fn expression(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut node = statement.children.first()?;
    while node.kind != "postfix_expression" {
        match node.children.iter().as_slice() {
            [only] => node = only,
            _ => return None,
        }
    }
    Some(node)
}

/// The start offsets of the statements that are the value of what holds them: the only statement
/// of a function with a result, of a getter, of a `map` closure or of a closure with a written
/// result, and of each branch of an `if` or `switch` used in such a place or as a value.
fn implicit_returns(root: &SyntaxNode) -> HashSet<usize> {
    let mut found = HashSet::new();
    visit(root, None, &mut found);
    found
}

fn visit(node: &SyntaxNode, parent: Option<&SyntaxNode>, found: &mut HashSet<usize>) {
    match node.kind.as_str() {
        "function_declaration" if gives_value(child(node, "function_signature")) => {
            if let Some(block) = child(node, "function_body").and_then(|body| child(body, "code_block")) {
                returned_block(block, found);
            }
        }
        "variable_declaration" | "subscript_declaration" if !returns_nothing(node) => {
            children(node, "code_block")
                .chain(node.children.iter().flat_map(|part| children(part, "getter_clause")).flat_map(|getter| children(getter, "code_block")))
                .for_each(|block| returned_block(block, found));
        }
        "postfix_expression" => mapped_closure(node).into_iter().for_each(|closure| returned_block(closure, found)),
        "closure_expression" if gives_value(child(node, "closure_signature")) => returned_block(node, found),
        "if_statement" | "switch_statement" if parent.is_some_and(|p| p.kind == "primary_expression") => {
            branches(node, found);
        }
        _ => {}
    }
    node.children.iter().for_each(|part| visit(part, Some(node), found));
}

fn gives_value(signature: Option<&SyntaxNode>) -> bool {
    signature
        .and_then(|s| child(s, "function_result"))
        .and_then(|result| child(result, "type_"))
        .is_some_and(|type_| !is_no_value(&compact(type_)))
}

/// Whether a property or subscript is declared to hold no value.
fn returns_nothing(declaration: &SyntaxNode) -> bool {
    ["type_annotation", "subscript_result"]
        .iter()
        .filter_map(|kind| child(declaration, kind))
        .any(|written| is_no_value(compact(written).trim_start_matches(':').trim_start_matches("->")))
}

fn is_no_value(type_: &str) -> bool {
    ["Void", "Swift.Void", "()", "Never"].contains(&type_)
}

/// The closure a `map`, `compactMap` or `flatMap` call is given.
fn mapped_closure(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    let [callee, argument] = call.children.iter().as_slice() else { return Vec::new() };
    let named = leaves(callee).last().copied().and_then(token);
    if !matches!(named, Some("map" | "compactMap" | "flatMap")) || has_leading_task(callee) {
        return Vec::new();
    }
    match argument.kind.as_str() {
        "trailing_closure" => child(argument, "closure_expression").into_iter().collect(),
        _ => descendants(argument, "function_call_argument")
            .into_iter()
            .filter_map(|a| a.children.last().and_then(|value| sole_closure(value)))
            .collect(),
    }
}

fn has_leading_task(callee: &SyntaxNode) -> bool {
    leaves(callee).first().copied().and_then(token) == Some("Task")
}

fn sole_closure(mut node: &SyntaxNode) -> Option<&SyntaxNode> {
    while node.kind != "closure_expression" {
        match node.children.iter().as_slice() {
            [only] => node = only,
            _ => return None,
        }
    }
    Some(node)
}

fn statements(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for part in &node.children {
        match part.kind.as_str() {
            "statement" => found.push(part),
            "statements" | "statements_impl" => found.extend(statements(part)),
            _ => {}
        }
    }
    found
}

fn returned_block(block: &SyntaxNode, found: &mut HashSet<usize>) {
    let [only] = statements(block)[..] else { return };
    found.insert(only.span.start_offset());
    let mut node = only;
    while let [inner] = node.children.iter().as_slice() {
        if matches!(inner.kind.as_str(), "if_statement" | "switch_statement") {
            if inner.kind == "switch_statement" || ends_in_else(inner) {
                branches(inner, found);
            }
            return;
        }
        node = inner;
    }
}

/// Whether an `if` chain has a plain `else`, without which it has no value.
fn ends_in_else(node: &SyntaxNode) -> bool {
    child(node, "else_clause").is_some_and(|clause| child(clause, "code_block").is_some() || child(clause, "if_statement").is_some_and(ends_in_else))
}

fn branches(node: &SyntaxNode, found: &mut HashSet<usize>) {
    match node.kind.as_str() {
        "code_block" | "switch_case" => returned_block(node, found),
        _ => node
            .children
            .iter()
            .filter(|part| matches!(part.kind.as_str(), "code_block" | "else_clause" | "if_statement" | "switch_cases" | "switch_case"))
            .for_each(|part| branches(part, found)),
    }
}
