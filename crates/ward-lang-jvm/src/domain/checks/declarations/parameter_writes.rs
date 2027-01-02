//! Assignments to parameters.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::jsyntax::{assignment_target, is_assignment};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_descendant, text, visits};

fn overwrites_first(body: &str, parameter: &str) -> bool {
    let start = format!("{{{parameter}=");
    if !body.starts_with(&start) || body.starts_with(&format!("{start}=")) {
        return false;
    }
    body.find(';')
        .is_some_and(|end| end > start.len() && !body[start.len()..end].contains(parameter))
}

/// A method that starts by assigning a parameter without reading it.
pub fn overwritten_parameter() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == members::METHOD)
            .into_iter()
            .map(|v| v.node)
            .filter(|method| {
                let body = kid(method, "methodBody").map(text).unwrap_or_default();
                kids(method, "formalParameters")
                    .into_iter()
                    .flat_map(all_descendants)
                    .filter(|n| n.kind == "formalParameter")
                    .any(|parameter| {
                        let last = all_descendants(parameter)
                            .into_iter()
                            .rfind(|n| n.kind == "identifier");
                        last.is_some_and(|id| overwrites_first(&body, &text(id)))
                    })
            })
            .map(|method| Hit::at(method.span))
            .collect()
    })
}

fn nearest_callable<'a>(up: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    up.iter()
        .rev()
        .find(|a| a.kind == members::METHOD || a.kind == members::CONSTRUCTOR)
        .copied()
}

/// An assignment to a parameter of the method or constructor it is in.
pub fn parameter_assignment() -> FindBoxed {
    let plain = Builtin::new("[A-Za-z_$][\\w$]*");
    Box::new(move |root, _| {
        let mut parameters = Vec::new();
        for list in visits(root, &|k| k == "formalParameters") {
            let Some(callable) = nearest_callable(&list.ancestors) else {
                continue;
            };
            for parameter in all_descendants(list.node)
                .into_iter()
                .filter(|n| n.kind == "formalParameter")
            {
                if let Some(id) =
                    first_descendant(parameter, "variableDeclaratorId", &BTreeSet::new())
                {
                    parameters.push((text(id), callable.span));
                }
            }
        }
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|v| is_assignment(v.node))
            .filter_map(|visit| {
                let callable = nearest_callable(&visit.ancestors)?;
                let target = assignment_target(visit.node);
                let known = plain.is_whole_match(&target)
                    && parameters
                        .iter()
                        .any(|(n, s)| *n == target && *s == callable.span);
                known.then(|| Hit::with(visit.node.children[1].span, target))
            })
            .collect()
    })
}
