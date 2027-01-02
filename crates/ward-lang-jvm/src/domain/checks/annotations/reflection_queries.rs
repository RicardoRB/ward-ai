//! Reflective queries of annotations that are not kept.
use crate::domain::checks::jnodes::{annotation_simple_name, annotation_texts, kid};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::regex::Builtin;

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// A retention that ends in `RUNTIME`.
static RUNTIME: LazyLock<Builtin> = LazyLock::new(|| pattern("RUNTIME\\)?$"));

fn is_runtime_retained(annotation_type: &Visit<'_>) -> bool {
    annotation_type
        .ancestors
        .iter()
        .rfind(|a| {
            matches!(
                a.kind.as_str(),
                "typeDeclaration"
                    | "classBodyDeclaration"
                    | "interfaceBodyDeclaration"
                    | "annotationTypeElementDeclaration"
            )
        })
        .is_some_and(|holder| {
            annotation_texts(holder)
                .iter()
                .any(|t| annotation_simple_name(t) == "Retention" && RUNTIME.is_match(t))
        })
}

/// A reflective annotation query for an annotation that is not kept at run time.
pub fn annotation_reflection() -> FindBoxed {
    let query = pattern(
        "^(isAnnotationPresent|getAnnotation|getDeclaredAnnotation|getAnnotationsByType|getDeclaredAnnotationsByType)\\((?:[\\w.]*\\.)?(\\w+)\\.class[,)]",
    );
    Box::new(move |root, _| {
        let mut hidden: BTreeSet<String> = ["Override", "SuppressWarnings"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        for visit in visits(root, &|k| k == "annotationTypeDeclaration") {
            if !is_runtime_retained(&visit) {
                hidden.extend(kid(visit.node, "identifier").map(text));
            }
        }
        visits(root, &|k| k == "methodCall")
            .into_iter()
            .filter(|v| {
                query
                    .captures(&text(v.node))
                    .is_some_and(|found| hidden.contains(found.text(2)))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
