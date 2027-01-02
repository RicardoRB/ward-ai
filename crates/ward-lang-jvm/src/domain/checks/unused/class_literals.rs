//! Class literals that are stored and never read.
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn uses_of(names: &[&SyntaxNode], name: &str) -> usize {
    names.iter().filter(|n| text(n) == name).count()
}

/// A local that stores a class literal and is never read.
pub fn unused_class_literal() -> FindBoxed {
    let literal = pattern("^(?:[\\w.]+\\.)?\\w+\\.class$");
    Box::new(move |root, _| {
        visits(root, &|k| {
            k == "methodDeclaration" || k == "constructorDeclaration"
        })
        .into_iter()
        .flat_map(|visit| {
            let inside = all_descendants(visit.node);
            let names: Vec<&SyntaxNode> = inside
                .iter()
                .copied()
                .filter(|n| n.kind == "identifier")
                .collect();
            inside
                .iter()
                .copied()
                .filter(|n| n.kind == "variableDeclarator")
                .filter(|d| {
                    kids(d, "variableInitializer")
                        .iter()
                        .any(|i| literal.is_whole_match(&text(i)))
                })
                .filter(|d| {
                    uses_of(
                        &names,
                        &kid(d, "variableDeclaratorId").map(text).unwrap_or_default(),
                    ) == 1
                })
                .map(|d| Hit::at(d.span))
                .collect::<Vec<_>>()
        })
        .collect()
    })
}
