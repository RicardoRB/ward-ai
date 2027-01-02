//! Small checks: InlineMe bodies, non-runtime annotation lookups and AutoValue subclasses.
use ward_analysis_engine::domain::regex::Builtin;
use super::jnodes::{annotation_simple_name, annotation_texts, kid, kids, members_of, name};
use super::members;
use super::finder_checks::{FindBoxed, Hit, TypedHitFind};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

fn statement_count(method: &SyntaxNode) -> usize {
    kid(method, "methodBody")
        .and_then(|body| kid(body, "block"))
        .map_or(0, |block| kids(block, "blockStatement").len())
}

/// A method marked `@InlineMe` whose body has more than one statement.
pub fn inline_me() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| {
            matches!(
                k,
                "classDeclaration" | "enumDeclaration" | "recordDeclaration"
            )
        }) {
            hits.extend(
                members_of(visit.node)
                    .into_iter()
                    .filter(|m| m.node.kind == members::METHOD)
                    .filter(|m| {
                        annotation_texts(m.holder)
                            .iter()
                            .any(|a| annotation_simple_name(a) == "InlineMe")
                    })
                    .filter(|m| statement_count(m.node) > 1)
                    .map(|m| Hit::with(m.node.span, name(m.node))),
            );
        }
        hits
    })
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

/// What `extends-auto-value` reads.
#[must_use]
pub fn auto_value_need() -> FactNeed {
    FactNeed::of(&["classDeclaration"], &[FactKind::Members])
}

/// A class that extends a class annotated `@AutoValue`.
pub fn extends_auto_value() -> TypedHitFind {
    Box::new(|root, types| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classDeclaration") {
            let class = visit.node;
            if name(class).starts_with("AutoValue_") {
                continue;
            }
            let parts = &class.children;
            let found = parts
                .windows(2)
                .find(|pair| pair[0].kind == "'extends'")
                .map(|pair| &pair[1]);
            let Some(superclass) = found else { continue };
            let annotated = types.members_of(&superclass.span).is_some_and(|known| {
                known
                    .annotations
                    .iter()
                    .any(|a| a == "com.google.auto.value.AutoValue")
            });
            if annotated {
                hits.push(Hit::with(class.span, text(superclass)));
            }
        }
        hits
    })
}
