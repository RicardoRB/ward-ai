//! Constructors of extensible classes that throw.
use crate::domain::checks::jnodes::{members_of, name};
use crate::domain::checks::members;
use crate::domain::checks::node_readers::declares_modifier;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn throws_in(node: &SyntaxNode) -> bool {
    node.children.iter().any(|child| {
        !matches!(child.kind.as_str(), "lambdaExpression" | "classBody")
            && (child.kind == "'throw'" || throws_in(child))
    })
}

fn has_final_finalize(class: &SyntaxNode) -> bool {
    members_of(class)
        .iter()
        .any(|m| m.holder.children.iter().any(|c| text(c) == "final") && name(m.node) == "finalize")
}

/// A constructor of an extensible class that throws.
pub fn constructor_throw() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .filter(|v| {
                !declares_modifier(&v.ancestors, "final")
                    && !declares_modifier(&v.ancestors, "private")
            })
            .filter(|v| !has_final_finalize(v.node))
            .flat_map(|v| {
                members_of(v.node)
                    .into_iter()
                    .filter(|m| !m.holder.children.iter().any(|c| text(c) == "private"))
                    .filter(|m| m.node.kind == members::CONSTRUCTOR && throws_in(m.node))
                    .map(|m| Hit::at(m.node.span))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}
