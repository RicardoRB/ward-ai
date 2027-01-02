//! The rules on a disposable value inside one method. `disposable-lost-before-dispose`: a local
//! that holds a disposable object the method created, and that is never disposed, or is disposed
//! by a later statement of its own block that a `return` or `throw` in between can skip. The value
//! must stay in the method: every use is a member access on it, and nothing hands it on, assigns it
//! or captures it. `disposable-passed-to-unawaited-task`: a local of a `using` that is passed to a
//! call whose task is dropped, so the task may still run when the `using` disposes it. The created
//! type and the type of the task must be known.

use super::body_locals::{Owner, Role, Variable, methods, scopes_of, variables};
use super::library::{as_call, call_parts, core, sole_expression};
use super::tree::DEFERRED;
use crate::domain::syntax::{child, contains, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::UnitScopes;
use ward_analysis_api::domain::types::{TypeMembers, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("disposable-lost-before-dispose", (KINDS, &[FactKind::Type, FactKind::Members], lost_before_dispose)),
    ("disposable-passed-to-unawaited-task", (KINDS, &[FactKind::Type, FactKind::Call], passed_to_unawaited_task)),
];

pub(super) const KINDS: &[&str] = &["type_", "parameter", "local_variable_declarator", "primary_expression", "object_creation_expression", "argument_value"];
const DISPOSABLE: [&str; 2] = ["System.IDisposable", "System.IAsyncDisposable"];
/// Disposable types that hold nothing to release.
const NOTHING_TO_RELEASE: [&str; 3] = ["System.IO.MemoryStream", "System.IO.StringReader", "System.IO.StringWriter"];
const RELEASES: [&str; 3] = ["Dispose", "DisposeAsync", "Close"];
const TASK: &str = "System.Threading.Tasks.Task";
const TASK_STARTERS: [&str; 2] = ["Run", "StartNew"];

fn implements_disposable(members: &TypeMembers) -> bool {
    members.ancestors.iter().any(|a| DISPOSABLE.contains(&a.name.as_str()))
}

/// Whether `node` creates an object of a disposable type that has something to release.
fn creates_disposable(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(written) = (node.kind == "object_creation_expression").then(|| child(node, "type_")).flatten() else { return false };
    let named = types.type_of(&node.span).filter(|t| t.array_depth == 0).map(|t| t.name.as_str());
    named.is_some_and(|n| !n.starts_with(TASK) && !NOTHING_TO_RELEASE.contains(&n)) && types.members_of(&written.span).is_some_and(implements_disposable)
}

pub(super) fn lost_before_dispose(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let scopes = scopes_of(root);
    let mut found: Vec<Span> = methods(root).into_iter().flat_map(|m| lost_in(m, &scopes, types)).collect();
    dropped_creations(root, types, &mut found);
    found
}

fn lost_in(method: &SyntaxNode, scopes: &UnitScopes, types: &UnitTypeFacts) -> Vec<Span> {
    variables(method, scopes)
        .iter()
        .filter(|v| v.owner == Owner::Local)
        .filter_map(|v| v.init.filter(|init| creates_disposable(init, types)).map(|init| (v, init)))
        .filter(|(v, init)| v.uses.iter().all(|u| u.role == Role::Receiver && !u.captured) && leaks(method, v, init))
        .map(|(_, init)| init.span)
        .collect()
}

/// Whether the object of `variable` is never disposed, or a return or throw can skip its disposal.
fn leaks(method: &SyntaxNode, variable: &Variable<'_>, creation: &SyntaxNode) -> bool {
    let mut releases = variable.uses.iter().filter(|u| u.member().is_some_and(|m| RELEASES.contains(&m.as_str())));
    match (releases.next(), releases.next()) {
        (None, _) => true,
        (Some(only), None) => only.call().is_some_and(|release| enclosing_list(method, &creation.span).is_some_and(|list| skipped_by_exit(list, &creation.span, release))),
        _ => false,
    }
}

/// The innermost list of statements that holds `target`.
fn enclosing_list<'a>(node: &'a SyntaxNode, target: &Span) -> Option<&'a SyntaxNode> {
    if !contains(&node.span, target) {
        return None;
    }
    node.children.iter().find_map(|c| enclosing_list(c, target)).or_else(|| (node.kind == "statement_list").then_some(node))
}

/// Whether `release` is a statement of `list` after the one with `declaration`, and an earlier
/// statement in between can leave the method.
fn skipped_by_exit(list: &SyntaxNode, declaration: &Span, release: &SyntaxNode) -> bool {
    let position = |span: &Span| list.children.iter().position(|c| contains(&c.span, span));
    let (Some(from), Some(to)) = (position(declaration), position(&release.span)) else { return false };
    let plain_statement = sole_expression(&list.children[to]).is_some_and(|e| e.span == release.span);
    plain_statement && from < to && list.children[from + 1..to].iter().any(leaves_method)
}

fn leaves_method(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        kind if DEFERRED.contains(&kind) => false,
        "return_statement" => true,
        "expression_statement" => text(node).starts_with("throw"),
        _ => node.children.iter().any(leaves_method),
    }
}

/// `new Disposable();` as a statement: nothing keeps the object, so nothing can dispose it.
fn dropped_creations(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "expression_statement"
        && let Some(creation) = sole_expression(node).filter(|e| creates_disposable(e, types))
    {
        found.push(creation.span);
    }
    node.children.iter().for_each(|c| dropped_creations(c, types, found));
}

pub(super) fn passed_to_unawaited_task(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let scopes = scopes_of(root);
    let mut found = Vec::new();
    for method in methods(root) {
        let all = variables(method, &scopes);
        let owned: Vec<&Variable<'_>> = all.iter().filter(|v| v.owner == Owner::Using).collect();
        if !owned.is_empty() {
            dropped_calls(method, &owned, types, &mut found);
        }
    }
    found
}

/// The calls used as statements, alone or assigned to a discard, whose task nothing awaits.
fn dropped_calls(node: &SyntaxNode, owned: &[&Variable<'_>], types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "expression_statement"
        && let Some(call) = sole_expression(node).map(discarded).filter(|c| starts_task(c) || returns_task(c, types))
        && let Some((_, args)) = call_parts(call)
        && args.iter().any(|arg| hands_on(call, arg, owned, types))
    {
        found.push(call.span);
    }
    node.children.iter().for_each(|c| dropped_calls(c, owned, types, found));
}

/// Whether the call is `Task.Run(...)` or `Task.Factory.StartNew(...)`, which start a task whatever the overload.
fn starts_task(call: &SyntaxNode) -> bool {
    as_call(call).is_some_and(|c| TASK_STARTERS.contains(&c.name.as_str()) && matches!(text(c.receiver).as_str(), "Task" | "System.Threading.Tasks.Task" | "Task.Factory" | "System.Threading.Tasks.Task.Factory"))
}

/// The call of `_ = call`, else the expression itself.
fn discarded(expression: &SyntaxNode) -> &SyntaxNode {
    match expression.children.as_slice() {
        [target, op, value] if expression.kind == "expression" && text(op) == "=" && text(target) == "_" => core(value),
        _ => expression,
    }
}

fn returns_task(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&call.span).and_then(|t| t.return_type.as_ref()).is_some_and(|r| r.array_depth == 0 && (r.name.starts_with(TASK) || r.name == "System.Threading.Tasks.ValueTask"))
}

/// Whether the argument is a `using` variable, or a lambda that uses one of known type and the call starts a task.
fn hands_on(call: &SyntaxNode, arg: &SyntaxNode, owned: &[&Variable<'_>], types: &UnitTypeFacts) -> bool {
    let value = core(arg);
    let starts_task = starts_task(call);
    owned.iter().flat_map(|v| &v.uses).any(|u| (u.role == Role::Argument && u.top.span == value.span) || (starts_task && u.captured && contains(&value.span, &u.ident.span) && types.type_of(&u.top.span).is_some()))
}
