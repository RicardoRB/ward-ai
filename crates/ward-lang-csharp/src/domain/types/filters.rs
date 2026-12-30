//! Whether a file adds an antiforgery validation filter to the filters of the whole application:
//! `options.Filters.Add(new AutoValidateAntiforgeryTokenAttribute())` and the like. A call that a
//! condition, a loop or a `try` decides does not count, and neither does a filter on a controller.

use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The kinds of node under which a call may not run.
const DECIDED: [&str; 4] = ["if_statement", "selection_statement", "iteration_statement", "try_statement"];

pub(super) fn adds_antiforgery(node: &SyntaxNode) -> bool {
    if DECIDED.contains(&node.kind.as_str()) {
        return false;
    }
    is_registration(node) || node.children.iter().any(adds_antiforgery)
}

/// `….Filters.Add(new X())`, `….Filters.Add(typeof(X))` or `….Filters.Add<X>()`, where `X` validates
/// antiforgery tokens.
fn is_registration(node: &SyntaxNode) -> bool {
    let [callee, rest @ ..] = node.children.as_slice() else { return false };
    if node.kind != "primary_expression" || rest.first().is_none_or(|open| text(open) != "(") {
        return false;
    }
    let [receiver, dot, name, generic @ ..] = callee.children.as_slice() else { return false };
    let receiver = text(receiver);
    let filters = receiver == "filters" || receiver == "Filters" || receiver.ends_with(".Filters");
    if text(dot) != "." || text(name) != "Add" || !filters {
        return false;
    }
    let argument = rest.get(1).map(text).unwrap_or_default();
    let written = match generic.first().and_then(|list| child(list, "type_argument")) {
        Some(typed) => text(typed),
        None => argument.strip_prefix("new").or_else(|| argument.strip_prefix("typeof(")).unwrap_or_default().to_owned(),
    };
    validates(&written)
}

/// Whether the written type, up to its arguments, is an attribute that validates antiforgery tokens.
fn validates(written: &str) -> bool {
    let name = written.split(['(', ')', '{']).next().unwrap_or_default();
    let name = name.rsplit(['.', ':']).next().unwrap_or_default().trim().to_ascii_lowercase();
    (name.starts_with("validate") || name.starts_with("autovalidate")) && name.contains("antiforgery") && name.ends_with("attribute")
}
