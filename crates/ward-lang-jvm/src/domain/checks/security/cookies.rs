//! Cookies that are never secured.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    CallTarget, FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// What `unsecured-cookie` reads.
#[must_use]
pub fn cookie_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

/// Reports `response.addCookie(cookie)` where the cookie is created in the method and never
/// secured.
pub fn unsecured_cookie(responses: BTreeSet<String>) -> TypedFind {
    let add = pattern("^(?:\\w+\\.)*addCookie\\((\\w+)\\)$");
    Box::new(move |root, types| {
        let mut spans = Vec::new();
        for visit in visits(root, &|kind| {
            matches!(kind, "methodDeclaration" | "constructorDeclaration")
        }) {
            let nodes = all_descendants(visit.node);
            for call in nodes.iter().filter(|n| n.kind == EXPRESSION) {
                if unsecured(call, &nodes, types, &add, &responses) {
                    spans.push(call.span);
                }
            }
        }
        spans
    })
}

fn unsecured(
    call: &SyntaxNode,
    nodes: &[&SyntaxNode],
    types: &UnitTypeFacts,
    add: &Builtin,
    responses: &BTreeSet<String>,
) -> bool {
    let Some(captured) = add.whole_captures(&text(call)) else {
        return false;
    };
    let variable = captured.text(1).to_owned();
    types
        .call_target(&call.span)
        .is_some_and(|t| is_add_cookie(t, responses))
        && created(nodes, &variable)
        && !secured(nodes, &variable)
}

fn is_add_cookie(target: &CallTarget, responses: &BTreeSet<String>) -> bool {
    target.name == "addCookie"
        && target
            .declaring_type
            .as_ref()
            .is_some_and(|ty| responses.contains(&ty.name))
}

fn created(nodes: &[&SyntaxNode], variable: &str) -> bool {
    let creation = pattern(&format!("^{}=new[\\w.]*Cookie\\(.*\\)$", quote(variable)));
    nodes
        .iter()
        .any(|node| creation.is_whole_match(&text(node)))
}

fn secured(nodes: &[&SyntaxNode], variable: &str) -> bool {
    let call = pattern(&format!("^{}\\.setSecure\\(.+\\)$", quote(variable)));
    nodes.iter().any(|node| call.is_whole_match(&text(node)))
}

fn quote(word: &str) -> String {
    word.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' {
                c.to_string()
            } else {
                format!("\\{c}")
            }
        })
        .collect()
}
