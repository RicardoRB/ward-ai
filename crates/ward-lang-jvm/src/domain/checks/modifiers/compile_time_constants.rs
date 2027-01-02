//! `@CompileTimeConstant` parameters that are not `final`.
use crate::domain::checks::jnodes::{annotation_simple_name, kid};
use crate::domain::checks::jsyntax::{assignment_target, assignments};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const HOLDERS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "variableModifier"];

fn holder_children(parameter: &SyntaxNode) -> Vec<&SyntaxNode> {
    parameter
        .children
        .iter()
        .filter(|c| HOLDERS.contains(&c.kind.as_str()))
        .collect()
}

fn has_annotation(node: &SyntaxNode) -> bool {
    node.kind == "annotation" || node.children.iter().any(has_annotation)
}

fn is_constant(parameter: &SyntaxNode) -> bool {
    let holders = holder_children(parameter);
    let annotated = holders.iter().any(|holder| {
        crate::domain::checks::finder_checks::all_descendants(holder)
            .into_iter()
            .chain(std::iter::once(*holder))
            .filter(|n| n.kind == "annotation")
            .any(|a| annotation_simple_name(&text(a)) == "CompileTimeConstant")
    });
    let is_final = holders
        .iter()
        .filter(|h| !has_annotation(h))
        .any(|h| text(h) == "final");
    annotated && !is_final
}

fn reassigned(parameter: &SyntaxNode, up: &[&SyntaxNode]) -> bool {
    let written = kid(parameter, "variableDeclaratorId")
        .map(text)
        .unwrap_or_default();
    if written.is_empty() {
        return false;
    }
    up.iter()
        .rev()
        .find(|a| a.kind == members::METHOD || a.kind == members::CONSTRUCTOR)
        .is_some_and(|callable| {
            assignments(callable)
                .into_iter()
                .any(|a| assignment_target(a) == written)
        })
}

/// A `@CompileTimeConstant` parameter that is neither `final` nor left unassigned.
pub fn non_final_compile_time_constant() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "formalParameter")
            .into_iter()
            .filter(|v| is_constant(v.node) && reassigned(v.node, &v.ancestors))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
