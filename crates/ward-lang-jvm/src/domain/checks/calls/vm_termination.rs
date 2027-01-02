//! Calls that stop the virtual machine.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// `System.exit` or `Runtime.halt` outside a `main` method.
pub fn terminate_vm() -> FindBoxed {
    let terminate =
        pattern("^(?:(?:java\\.lang\\.)?System|Runtime\\.getRuntime\\(\\))\\.(?:exit|halt)\\(");
    Box::new(move |root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|visit| terminate.is_match(&text(visit.node)) && !in_main(&visit.ancestors))
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

fn in_main(up: &[&SyntaxNode]) -> bool {
    up.iter()
        .rev()
        .find(|node| node.kind == "methodDeclaration")
        .is_some_and(|method| {
            method
                .children
                .iter()
                .any(|c| c.kind == "identifier" && text(c) == "main")
        })
}
