//! Declarations with more than one qualifier.
use crate::domain::checks::jnodes::{annotation_simple_name, holder_modifiers, kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

// ---- qualifier-count ----

const DECLARATIONS: [&str; 4] = [
    "formalParameter",
    "localVariableDeclaration",
    "classBodyDeclaration",
    "typeDeclaration",
];

fn annotation_names(declaration: &SyntaxNode) -> Vec<String> {
    let mut texts = holder_modifiers(declaration);
    texts.extend(kids(declaration, "variableModifier").into_iter().map(text));
    texts.into_iter().filter(|t| t.starts_with('@')).collect()
}

fn qualifier_names(root: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::from(["Named".to_owned()]);
    for visit in visits(root, &|k| k == "annotationTypeDeclaration") {
        let qualifier = visit
            .ancestors
            .iter()
            .rev()
            .find(|a| DECLARATIONS.contains(&a.kind.as_str()))
            .is_some_and(|wrapper| {
                annotation_names(wrapper)
                    .iter()
                    .any(|t| annotation_simple_name(t) == "Qualifier")
            });
        if qualifier && let Some(id) = kid(visit.node, "identifier") {
            names.insert(text(id));
        }
    }
    names
}

/// A declaration with two or more qualifier annotations.
pub fn qualifier_count() -> FindBoxed {
    Box::new(|root, _| {
        let qualifiers = qualifier_names(root);
        visits(root, &|k| DECLARATIONS.contains(&k))
            .into_iter()
            .filter(|visit| {
                let distinct: BTreeSet<String> = annotation_names(visit.node)
                    .iter()
                    .map(|t| annotation_simple_name(t).to_owned())
                    .filter(|n| qualifiers.contains(n))
                    .collect();
                distinct.len() >= 2
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}
