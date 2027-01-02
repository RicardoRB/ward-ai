//! Test methods that no annotation runs.
use crate::domain::checks::jnodes::{kid, members_of, simple_name};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const CLASS: &str = "classDeclaration";

fn is_test_annotation(annotation: &str) -> bool {
    let bare = annotation.split('(').next().unwrap_or(annotation);
    let bare = bare.strip_prefix('@').unwrap_or(bare);
    matches!(
        simple_name(bare),
        "Test" | "ParameterizedTest" | "RepeatedTest" | "TestFactory" | "TestTemplate"
    )
}

fn written_modifiers(holder: &SyntaxNode) -> Vec<String> {
    holder
        .children
        .iter()
        .filter(|c| matches!(c.kind.as_str(), "modifier" | "classOrInterfaceModifier"))
        .map(text)
        .collect()
}

/// A package-private void method with no parameters in a test class that has no test annotation.
pub fn detached_test_case() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .map(|v| members_of(v.node))
            .filter(|all| {
                all.iter().any(|m| {
                    written_modifiers(m.holder)
                        .iter()
                        .any(|w| w.starts_with('@') && is_test_annotation(w))
                })
            })
            .flatten()
            .filter(|m| {
                let modifiers = written_modifiers(m.holder);
                m.node.kind == members::METHOD
                    && !modifiers.iter().any(|w| {
                        w.starts_with('@')
                            || matches!(w.as_str(), "private" | "protected" | "static")
                    })
                    && kid(m.node, "typeTypeOrVoid").map(text).as_deref() == Some("void")
                    && all_descendants(m.node)
                        .iter()
                        .all(|n| n.kind != "formalParameter")
            })
            .map(|m| Hit::at(m.node.span))
            .collect()
    })
}
