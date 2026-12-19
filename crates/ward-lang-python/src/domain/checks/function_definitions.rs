//! Checks of function definitions: assignments to `self` or `cls`, implicit `Optional` and properties that never return.
use super::bodies::own_scope;
use super::helpers::{MethodSignature, bare_name, binding_targets, decorated_with, is_token, of_kinds, unwrap_any};
use super::statements::{words, body, block_of};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// An assignment to `self` or `cls` inside a method, which only rebinds the local name.
#[must_use]
pub fn self_or_cls_assignment(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| {
            v.ancestors.iter().rev().find(|a| matches!(a.kind.as_str(), "funcdef" | "classdef")).is_some_and(|a| a.kind == "classdef")
                && !decorated_with(&v.ancestors, "staticmethod")
        })
        .filter_map(|v| {
            let signature = MethodSignature::of(v.node)?;
            let first = (*signature.positional_names().first()?).to_owned();
            matches!(first.as_str(), "self" | "cls").then_some((v.node, first))
        })
        .flat_map(|(function, first)| {
            own_scope(function, &["expr_stmt"])
                .into_iter()
                .flat_map(binding_targets)
                .filter(|t| bare_name(t).as_deref() == Some(first.as_str()))
                .map(|t| Hit::at(t.span))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A parameter annotated with a plain type whose default is `None`.
#[must_use]
pub fn implicit_optional(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    const PLAIN: [&str; 21] = [
        "int", "str", "float", "bool", "bytes", "complex", "list", "dict", "set", "tuple", "frozenset", "List", "Dict",
        "Set", "Tuple", "FrozenSet", "Sequence", "Mapping", "Iterable", "Callable", "Type",
    ];
    of_kinds(root, &["typedargslist"])
        .into_iter()
        .flat_map(|v| {
            let kids = &v.node.children;
            (0..kids.len().saturating_sub(2))
                .filter(|&at| kids[at].kind == "tfpdef" && is_token(&kids[at + 1], "=") && words(&kids[at + 2]) == ["None"])
                .filter(|&at| {
                    let annotation: Vec<String> = kids[at].children.iter().skip(2).flat_map(words).collect();
                    annotation.first().is_some_and(|w| PLAIN.contains(&w.as_str()))
                        && !annotation.iter().any(|w| matches!(w.as_str(), "None" | "Optional" | "Any" | "object"))
                })
                .map(|at| Hit::at(kids[at].span))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn is_placeholder(statement: &SyntaxNode) -> bool {
    let all = words(statement);
    statement.kind == "pass_stmt"
        || all == ["..."]
        || (statement.kind == "expr_stmt" && all.len() == 1 && unwrap_any(statement).kind == "STRING")
}

/// A `@property` that has statements but never returns, yields or raises, so it gives `None`.
#[must_use]
pub fn property_without_return(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| {
            decorated_with(&v.ancestors, "property")
                && !decorated_with(&v.ancestors, "abstractmethod")
                && block_of(v.node).is_some_and(|b| body(b).iter().any(|s| !is_placeholder(s)))
                && own_scope(v.node, &["return_stmt", "yield_expr", "raise_stmt"]).is_empty()
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}
