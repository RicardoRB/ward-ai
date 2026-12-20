//! Calls of the `requests` library and of the `httpx` event hooks, read through the imports of the
//! file, so a name that only looks like the library is left alone.
use super::batch14::{is_keyword, parse_call};
use super::bodies::{assigned_names, parameter_names};
use super::django_settings::shapes;
use super::helpers::of_kinds;
use super::resolution::{enclosing_function_name, has_parameter, imports_package};
use super::support::Hit;
use crate::domain::summary::origins::Origins;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Shape, Visit, leaves, text};

const METHODS: [&str; 8] = ["get", "post", "put", "delete", "patch", "head", "options", "request"];
const SESSIONS: [&str; 3] = ["requests.Session", "requests.session", "requests.sessions.Session"];

/// The `requests` function a dotted name resolved through the imports stands for.
fn is_requests_function(resolved: &str) -> bool {
    resolved
        .strip_prefix("requests.")
        .map(|rest| rest.strip_prefix("api.").unwrap_or(rest))
        .is_some_and(|name| METHODS.contains(&name))
}

/// Whether a function around the visit binds `name` itself, so the name is not the import.
fn rebound(visit: &Visit<'_>, name: &str) -> bool {
    visit.ancestors.iter().filter(|a| a.kind == "funcdef").any(|function| {
        parameter_names(function).contains(name) || assigned_names(function).contains(name)
    })
}

/// Whether the call is a `requests` function, or a method of a `requests` session, by the origin
/// of the name it is called on.
fn is_requests_call(visit: &Visit<'_>, path: &[String], origins: &Origins) -> bool {
    let Some(head) = path.first() else { return false };
    let resolved = origins.resolve(&path.join("."));
    if is_requests_function(&resolved) && origins.is_imported(head) {
        return !rebound(visit, head);
    }
    path.len() == 2
        && METHODS.contains(&path[1].as_str())
        && origins.built_from(head).is_some_and(|callee| SESSIONS.contains(&callee))
        && !has_parameter(visit, head)
}

/// A call of the `requests` library, or of a session of it, without a `timeout`.
#[must_use]
pub fn request_without_timeout(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let origins = Origins::of(root);
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| {
            parse_call(visit.node).is_some_and(|call| {
                is_requests_call(visit, &call.path, &origins)
                    && !call.arguments.iter().any(|argument| is_keyword(argument) && argument[0] == "timeout")
            })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

const FROM_REQUEST: &str = "(| (atom_expr #request (trailer '.' #args|GET|POST|form|values|json|data|files|cookies|headers) ..) (expr .. (^ (atom_expr #request (trailer '.' #args|GET|POST|form|values|json|data|files|cookies|headers) ..)) ..) (arglist (| (atom_expr #request (trailer '.' #args|GET|POST|form|values|json|data|files|cookies|headers) ..) (expr .. (^ (atom_expr #request (trailer '.' #args|GET|POST|form|values|json|data|files|cookies|headers) ..)) ..)) ',' ..))";

static FORWARDING: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        &format!("(atom_expr #requests|httpx (trailer '.' _) (trailer '(' {FROM_REQUEST} ..) ..)"),
        &format!("(atom_expr #urllib (trailer '.' #request) (trailer '.' #urlopen) (trailer '(' {FROM_REQUEST} ..) ..)"),
        &format!("(atom_expr #urlopen (trailer '(' {FROM_REQUEST} ..) ..)"),
    ])
});

/// The names a statement that sets or reads `event_hooks` of an httpx client mentions.
fn hook_names(root: &SyntaxNode) -> BTreeSet<String> {
    if !imports_package(root, "httpx") {
        return BTreeSet::new();
    }
    of_kinds(root, &["expr_stmt", "atom_expr"])
        .into_iter()
        .map(|visit| leaves(visit.node).into_iter().map(text).collect::<Vec<_>>())
        .filter(|words| words.iter().any(|word| word == "event_hooks"))
        .flatten()
        .collect()
}

/// Whether the visit is in an httpx event hook whose `request` parameter is the outgoing request.
fn in_event_hook(visit: &Visit<'_>, hooks: &BTreeSet<String>) -> bool {
    has_parameter(visit, "request") && enclosing_function_name(visit).is_some_and(|name| hooks.contains(&name))
}

/// A request library call whose address comes from the `request` of a web framework.
#[must_use]
pub fn server_side_request_forgery(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let hooks = hook_names(root);
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| FORWARDING.iter().any(|shape| shape.matches(visit.node)) && !in_event_hook(visit, &hooks))
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
