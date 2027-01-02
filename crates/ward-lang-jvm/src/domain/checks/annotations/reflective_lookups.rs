//! Lookups of annotations that are not kept at run time.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{annotation_simple_name, annotation_texts, kid};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

const HOLDERS: [&str; 4] = [
    "typeDeclaration",
    "classBodyDeclaration",
    "interfaceBodyDeclaration",
    "annotationTypeElementDeclaration",
];

/// A retention that ends in `RUNTIME`.
static RUNTIME: LazyLock<Builtin> = LazyLock::new(|| regex("RUNTIME\\)?$"));

fn is_runtime(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rev()
        .find(|a| HOLDERS.contains(&a.kind.as_str()))
        .is_some_and(|holder| {
            annotation_texts(holder)
                .iter()
                .any(|a| annotation_simple_name(a) == "Retention" && RUNTIME.is_match(a))
        })
}

/// A lookup of an annotation that is not kept at run time.
pub fn non_runtime_annotation_lookup() -> FindBoxed {
    let lookup = regex(
        "\\.(?:isAnnotationPresent|getAnnotation|getDeclaredAnnotation|getAnnotationsByType|getDeclaredAnnotationsByType)\\((?:[\\w.]*\\.)?(\\w+)\\.class\\)$",
    );
    Box::new(move |root, _| {
        let hidden: Vec<String> = visits(root, &|k| k == "annotationTypeDeclaration")
            .into_iter()
            .filter(|visit| !is_runtime(&visit.ancestors))
            .filter_map(|visit| kid(visit.node, "identifier").map(text))
            .collect();
        if hidden.is_empty() {
            return Vec::new();
        }
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|visit| {
                lookup
                    .captures(&text(visit.node))
                    .is_some_and(|found| hidden.iter().any(|h| h == found.text(1)))
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}
