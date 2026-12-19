//! Mutable values shared by every instance or key: dataclass field defaults and `dict.fromkeys`.
use super::batch14::parse_call;
use super::helpers::{decorator_names, is_token, of_kinds, unwrap_any};
use super::statements::{words, body, block_of};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

fn is_mutable_literal(node: &SyntaxNode) -> bool {
    let atom = unwrap_any(node);
    atom.kind == "atom" && atom.children.first().is_some_and(|c| is_token(c, "[") || is_token(c, "{"))
}

/// A dataclass field whose default is a list, dict or set literal, which Python rejects.
#[must_use]
pub fn mutable_dataclass_default(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["classdef"])
        .into_iter()
        .filter(|v| {
            v.parent().is_some_and(|d| {
                d.kind == "decorated" && decorator_names(d).iter().any(|n| n.rsplit('.').next() == Some("dataclass"))
            })
        })
        .filter_map(|v| block_of(v.node))
        .flat_map(|block| {
            body(block)
                .into_iter()
                .filter(|s| s.kind == "expr_stmt")
                .filter_map(|s| {
                    let [_, annotated] = s.children.as_slice() else { return None };
                    let [_, annotation, equals, value] = annotated.children.as_slice() else { return None };
                    (annotated.kind == "annassign"
                        && is_token(equals, "=")
                        && !words(annotation).iter().any(|w| w == "ClassVar")
                        && is_mutable_literal(value))
                        .then(|| Hit::at(value.span))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// `dict.fromkeys(keys, [])`, where every key shares the one mutable value.
#[must_use]
pub fn mutable_fromkeys_value(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|v| {
            parse_call(v.node).is_some_and(|call| {
                call.path == ["dict", "fromkeys"]
                    && call.arguments.get(1).is_some_and(|a| {
                        matches!(a.first().map(String::as_str), Some("[" | "{"))
                            || ["list", "dict", "set"].iter().any(|w| a == &[(*w).to_owned(), "(".to_owned(), ")".to_owned()])
                    })
            })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}
