//! Tests that the `Enclosed` runner does not run.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{
    members_of,
    modifiers, name,
};
use crate::domain::checks::jsyntax::annotations_of;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::visits;

const CLASS: &str = "classDeclaration";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// A `@Test` method in a class run with the `Enclosed` runner.
pub fn enclosed_runner_tests() -> FindBoxed {
    let enclosed = pattern("^@(?:\\w+\\.)*RunWith\\(.*Enclosed\\.class\\)$");
    Box::new(move |root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .filter(|visit| modifiers(visit).iter().any(|m| enclosed.is_whole_match(m)))
            .flat_map(|visit| members_of(visit.node))
            .filter(|m| m.node.kind == members::METHOD && annotations_of(m.holder).contains("Test"))
            .map(|m| Hit::with(m.node.span, name(m.node)))
            .collect()
    })
}
