//! Modifiers that an annotation asks for.
use crate::domain::checks::jnodes::{annotation_simple_name, annotation_texts, holder_modifiers, kid};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// A constant of `Modifier`.
static MODIFIER_NAME: LazyLock<Builtin> =
    LazyLock::new(|| pattern("(?:Modifier\\.)?([A-Z]+)"));

fn modifiers_in(annotation: &str) -> BTreeSet<String> {
    let rest = annotation.find('(').map_or("", |at| &annotation[at + 1..]);
    MODIFIER_NAME
        .captures_all(rest)
        .iter()
        .map(|c| c.text(1).to_lowercase())
        .collect()
}

fn required_modifiers_by_annotation(
    root: &SyntaxNode,
) -> std::collections::BTreeMap<String, BTreeSet<String>> {
    let mut required = std::collections::BTreeMap::new();
    for visit in visits(root, &|k| k == "annotationTypeDeclaration") {
        let name = kid(visit.node, "identifier").map(text).unwrap_or_default();
        let Some(holder) = visit.ancestors.last() else {
            continue;
        };
        for written in annotation_texts(holder)
            .iter()
            .filter(|t| annotation_simple_name(t) == "RequiredModifiers")
        {
            required.insert(name.clone(), modifiers_in(written));
        }
    }
    required
}

/// A declaration with an annotation that requires modifiers it does not declare.
pub fn required_modifiers() -> FindBoxed {
    Box::new(|root, _| {
        let required = required_modifiers_by_annotation(root);
        if required.is_empty() {
            return Vec::new();
        }
        visits(root, &|k| k == members::MEMBER || k == "typeDeclaration")
            .into_iter()
            .filter(|v| {
                let held = holder_modifiers(v.node);
                annotation_texts(v.node)
                    .iter()
                    .filter_map(|a| required.get(annotation_simple_name(a)))
                    .any(|wanted| !wanted.iter().all(|w| held.contains(w)))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
