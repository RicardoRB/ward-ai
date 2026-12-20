//! Calls of the `requests` library, read through the imports of the file, so a name that only
//! looks like the library is left alone.
use super::batch14::{Call, is_keyword, parse_call, split_arguments};
use super::bodies::{assigned_names, parameter_names};
use super::helpers::of_kinds;
use super::resolution::{has_parameter, may_be_bound};
use super::support::Hit;
use crate::domain::summary::origins::Origins;
use std::borrow::Cow;
use std::cell::OnceCell;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, leaves, text};

const METHODS: [&str; 8] = ["get", "post", "put", "delete", "patch", "head", "options", "request"];
const SESSIONS: [&str; 3] = ["requests.Session", "requests.session", "requests.sessions.Session"];
const LIBRARY: &str = "requests";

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

/// What the file says about the names a request is made on.
struct Requests<'t> {
    root: &'t SyntaxNode,
    origins: Origins,
    unbound: OnceCell<bool>,
}

impl<'t> Requests<'t> {
    fn of(root: &'t SyntaxNode) -> Self {
        Self { root, origins: Origins::of(root), unbound: OnceCell::new() }
    }

    /// Whether the file binds `requests` nowhere: it comes from a star import or a framework, and
    /// stands for the library.
    fn is_unbound(&self) -> bool {
        *self.unbound.get_or_init(|| !may_be_bound(self.root, LIBRARY))
    }

    /// Whether the dotted `path` names a `requests` function the file imports, or, with `requests`
    /// bound nowhere, the library itself.
    fn is_function(&self, visit: &Visit<'_>, path: &[String]) -> bool {
        let Some(head) = path.first() else { return false };
        if !is_requests_function(&self.origins.resolve(&path.join("."))) {
            return false;
        }
        if self.origins.is_imported(head) {
            return !rebound(visit, head);
        }
        head == LIBRARY && self.is_unbound()
    }

    /// Whether `path` calls the constructor of a `requests` session the file imports.
    fn is_session_constructor(&self, visit: &Visit<'_>, path: &[String]) -> bool {
        path.first().is_some_and(|head| self.origins.is_imported(head) && !rebound(visit, head))
            && SESSIONS.contains(&self.origins.resolve(&path.join(".")).as_str())
    }

    /// Whether `name` is a session: bound to a call of its constructor, or by a `with` around the
    /// visit.
    fn is_session(&self, visit: &Visit<'_>, name: &str) -> bool {
        !has_parameter(visit, name)
            && (self.origins.built_from(name).is_some_and(|callee| SESSIONS.contains(&callee))
                || self.bound_by_with(visit, name))
    }

    fn bound_by_with(&self, visit: &Visit<'_>, name: &str) -> bool {
        visit
            .ancestors
            .iter()
            .filter(|ancestor| ancestor.kind == "with_stmt")
            .flat_map(|with| with.children.iter().filter(|item| item.kind == "with_item"))
            .any(|item| self.item_binds_session(visit, item, name))
    }

    /// Whether the `with` item is `requests.Session() as name`.
    fn item_binds_session(&self, visit: &Visit<'_>, item: &SyntaxNode, name: &str) -> bool {
        let [call, keyword, target] = item.children.as_slice() else { return false };
        text(keyword) == "as"
            && leaves(target).len() == 1
            && text(leaves(target)[0]) == name
            && parse_call(call).is_some_and(|made| made.after.is_empty() && self.is_session_constructor(visit, &made.path))
    }

    /// Whether the call makes a request with the library and gives no `timeout`.
    fn lacks_timeout(&self, visit: &Visit<'_>, call: &Call) -> bool {
        self.request_arguments(visit, call)
            .is_some_and(|arguments| !arguments.iter().any(|argument| is_keyword(argument) && argument[0] == "timeout"))
    }

    /// The arguments of the request the call makes, when it makes one with the library.
    fn request_arguments<'c>(&self, visit: &Visit<'_>, call: &'c Call) -> Option<Cow<'c, [Vec<String>]>> {
        if self.is_function(visit, &call.path) || self.is_session_method(visit, &call.path) {
            return Some(Cow::Borrowed(call.arguments.as_slice()));
        }
        self.chained_session_arguments(visit, call).map(Cow::Owned)
    }

    /// Whether `path` is a request method on a session name.
    fn is_session_method(&self, visit: &Visit<'_>, path: &[String]) -> bool {
        matches!(path, [name, method] if METHODS.contains(&method.as_str()) && self.is_session(visit, name))
    }

    /// The arguments of `requests.Session().get(...)`, a request on a session built in place.
    fn chained_session_arguments(&self, visit: &Visit<'_>, call: &Call) -> Option<Vec<Vec<String>>> {
        let [dot, method, rest @ ..] = call.after.as_slice() else { return None };
        (dot == "." && METHODS.contains(&method.as_str()) && self.is_session_constructor(visit, &call.path))
            .then(|| split_arguments(rest).map(|(arguments, _)| arguments))
            .flatten()
    }
}

/// A call of the `requests` library, or of a session of it, without a `timeout`.
#[must_use]
pub fn request_without_timeout(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let requests = Requests::of(root);
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| parse_call(visit.node).is_some_and(|call| requests.lacks_timeout(visit, &call)))
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
