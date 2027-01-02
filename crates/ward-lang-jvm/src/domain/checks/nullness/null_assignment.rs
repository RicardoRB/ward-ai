//! Assignments of `null`.
use crate::domain::checks::node_readers::{field_declarations};
use crate::domain::checks::node_readers::{modifier_words};
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn field_names(field: &SyntaxNode) -> Vec<String> {
    all_descendants(field)
        .into_iter()
        .filter(|node| node.kind == "variableDeclaratorId")
        .flat_map(|id| id.children.iter())
        .filter(|c| c.kind == "identifier")
        .map(text)
        .collect()
}

/// `target = null` where the target is not a final field of an enclosing class.
pub fn null_assignment() -> FindBoxed {
    let assignment = pattern("^([\\w.\\[\\]]+)=null$");
    Box::new(move |root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|visit| {
                assignment.captures(&text(visit.node)).is_some_and(|found| {
                    let target = found.text(1);
                    let name = target.rsplit('.').next().unwrap_or(target);
                    !visit
                        .ancestors
                        .iter()
                        .filter(|n| n.kind == "classDeclaration")
                        .any(|class| declares_final(class, name))
                })
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

fn declares_final(class: &SyntaxNode, name: &str) -> bool {
    field_declarations(class).into_iter().any(|field| {
        modifier_words(field).iter().any(|m| m == "final")
            && field_names(members::declaration_of(field))
                .iter()
                .any(|n| n == name)
    })
}
