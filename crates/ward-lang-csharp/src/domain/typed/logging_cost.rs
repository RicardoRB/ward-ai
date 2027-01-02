//! `expensive-logging-argument`: a logger call (`LogDebug`, `LogInformation`, ...) with a message
//! argument that calls a method or creates an object, outside an `if` that asks the logger
//! `IsEnabled`. The arguments of a logging call are evaluated whether or not the level is on.
//! `nameof` and `GetType()` are cheap and do not count. The receiver must be known to be an `ILogger`.

use super::logging::log_calls;
use crate::domain::syntax::{between, child, contains, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("expensive-logging-argument", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = super::library::FACT_KINDS;
const CHEAP_CALLS: [&str; 2] = ["nameof", "GetType"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut guards = Vec::new();
    guarded_regions(root, &mut guards);
    log_calls(root, types)
        .into_iter()
        .filter(|log| log.call.args[log.template + 1..].iter().any(|arg| costs(arg)) && !guards.iter().any(|g| contains(g, &log.call.node.span)))
        .map(|log| log.call.node.span)
        .collect()
}

/// The spans guarded by `IsEnabled`: an `if` that asks it, and what follows an `if (!...IsEnabled(...))`
/// in the same block, which an early exit keeps from running.
fn guarded_regions(node: &SyntaxNode, found: &mut Vec<Span>) {
    if node.kind == "if_statement" && asks_enabled(node) {
        found.push(node.span);
    }
    for statement in &node.children {
        if let Some(guard) = sole_if(statement).filter(|g| text(child(g, "boolean_expression").unwrap_or(g)).starts_with('!')) && asks_enabled(guard) {
            found.push(between(&statement.span, &node.span));
        }
    }
    node.children.iter().for_each(|c| guarded_regions(c, found));
}

fn asks_enabled(if_statement: &SyntaxNode) -> bool {
    child(if_statement, "boolean_expression").is_some_and(|c| text(c).contains("IsEnabled("))
}

/// The `if` a statement is, through the nodes that only wrap it.
fn sole_if(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.children.as_slice() {
        [only] if node.kind != "if_statement" => sole_if(only),
        _ if node.kind == "if_statement" => Some(node),
        _ => None,
    }
}

/// Whether evaluating the expression calls something or builds an object.
fn costs(node: &SyntaxNode) -> bool {
    if node.kind == "object_creation_expression" || is_call(node) {
        return true;
    }
    !matches!(node.kind.as_str(), "lambda_expression" | "anonymous_method_expression") && node.children.iter().any(costs)
}

fn is_call(node: &SyntaxNode) -> bool {
    let [callee, open, ..] = node.children.as_slice() else { return false };
    if node.kind != "primary_expression" || text(open) != "(" {
        return false;
    }
    let name = text(callee);
    !CHEAP_CALLS.contains(&name.rsplit('.').next().unwrap_or(&name))
}
