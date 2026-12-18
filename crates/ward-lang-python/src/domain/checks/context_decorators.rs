//! Generator context managers that skip cleanup when the body raises, and decorators stacked in
//! an order that breaks them.
use super::bodies::own_scope;
use super::helpers::{decorator_names, of_kinds};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::visits;

const MANAGERS: [&str; 4] = [
    "contextmanager",
    "contextlib.contextmanager",
    "asynccontextmanager",
    "contextlib.asynccontextmanager",
];
const SCOPES: [&str; 4] = ["funcdef", "async_funcdef", "lambdef", "classdef"];

/// The `decorated` node of a function: its parent, or its grandparent for an `async def`.
fn decorated_of<'t>(ancestors: &[&'t SyntaxNode]) -> Option<&'t SyntaxNode> {
    ancestors.iter().rev().take(2).find(|a| a.kind == "decorated").copied()
}

/// Whether `ancestor` is a `try` whose body holds `inner` and that runs code when the body raises.
fn protects(ancestor: &SyntaxNode, inner: &SyntaxNode) -> bool {
    let in_body = ancestor
        .children
        .iter()
        .find(|c| c.kind == "block")
        .is_some_and(|body| body.span.start_offset() <= inner.span.start_offset() && inner.span.end_offset() <= body.span.end_offset());
    let handles = ancestor.children.iter().any(|c| c.kind == "except_clause" || c.kind == "'finally'");
    ancestor.kind == "try_stmt" && in_body && handles
}

/// Whether a statement follows the yield in `block` or an enclosing block of the function.
fn code_follows(chain: &[&SyntaxNode]) -> bool {
    chain.windows(2).any(|pair| {
        pair[0].kind == "block"
            && pair[0].children.iter().any(|c| matches!(c.kind.as_str(), "stmt" | "simple_stmts") && c.span.start_offset() >= pair[1].span.end_offset())
    })
}

/// A `yield` of a generator context manager that no `try` or `with` guards, with code after it.
#[must_use]
pub fn fallible_context_manager(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for function in of_kinds(root, &["funcdef"]) {
        let Some(decorated) = decorated_of(&function.ancestors) else { continue };
        if !decorator_names(decorated).iter().any(|name| MANAGERS.contains(&name.as_str())) {
            continue;
        }
        for point in visits(function.node, &|kind| kind == "yield_expr") {
            let chain = point.chain();
            if chain.iter().skip(1).any(|a| SCOPES.contains(&a.kind.as_str())) {
                continue;
            }
            let guarded = chain.windows(2).any(|pair| protects(pair[0], pair[1]) || pair[0].kind == "with_stmt");
            if !guarded && code_follows(&chain) {
                found.push(Hit::at(point.node.span));
            }
        }
    }
    found
}

const SHAPING: [&str; 3] = ["property", "classmethod", "staticmethod"];

/// An `abstractmethod` decorator written above `property`, `classmethod` or `staticmethod`.
#[must_use]
pub fn incorrect_decorator_order(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["decorated"])
        .into_iter()
        .filter_map(|visit| {
            let names = decorator_names(visit.node);
            let marks = own_scope(visit.node, &["decorator"]);
            let abstract_at = names.iter().position(|n| n == "abstractmethod" || n == "abc.abstractmethod");
            abstract_at
                .filter(|at| names[at + 1..].iter().any(|n| SHAPING.contains(&n.as_str())))
                .and_then(|at| marks.get(at).map(|mark| Hit::at(mark.span)))
        })
        .collect()
}
