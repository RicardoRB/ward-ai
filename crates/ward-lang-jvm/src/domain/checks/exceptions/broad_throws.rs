//! `throws Exception`.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::jsyntax::annotations_of;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const IGNORED_ANNOTATIONS: [&str; 14] = [
    "Override",
    "Test",
    "RepeatedTest",
    "ParameterizedTest",
    "TestFactory",
    "TestTemplate",
    "BeforeEach",
    "AfterEach",
    "BeforeAll",
    "AfterAll",
    "Before",
    "After",
    "BeforeClass",
    "AfterClass",
];

fn is_ignored_member(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rfind(|n| n.kind == members::MEMBER)
        .is_some_and(|member| {
            annotations_of(member)
                .iter()
                .any(|a| IGNORED_ANNOTATIONS.contains(&a.as_str()))
        })
}

/// A method or constructor that declares `Exception` in its throws clause.
pub fn throws_exception() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == members::METHOD || k == members::CONSTRUCTOR)
            .into_iter()
            .filter(|v| !is_ignored_member(&v.ancestors))
            .flat_map(|v| kids(v.node, "qualifiedNameList"))
            .filter(|list| {
                list.children
                    .iter()
                    .any(|c| matches!(text(c).as_str(), "Exception" | "java.lang.Exception"))
            })
            .map(|list| Hit::at(list.span))
            .collect()
    })
}
