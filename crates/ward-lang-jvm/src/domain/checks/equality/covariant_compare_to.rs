//! `compareTo` of the own type without `Comparable`.
use crate::domain::checks::node_readers::methods;
use crate::domain::checks::jnodes::name;
use crate::domain::checks::supertypes::superclass;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn implements_generic_comparable(class: &SyntaxNode) -> bool {
    class
        .children
        .windows(2)
        .any(|pair| pair[0].kind == "'implements'" && text(&pair[1]).contains("Comparable<"))
}

fn declares_covariant_only(class: &SyntaxNode) -> bool {
    let own = name(class);
    let signatures: Vec<Vec<String>> = methods(class)
        .into_iter()
        .filter(|m| name(m) == "compareTo")
        .map(crate::domain::checks::jnodes::parameter_types)
        .collect();
    signatures.iter().any(|p| *p == [own.clone()])
        && !signatures.iter().any(|p| *p == ["Object".to_owned()])
}

/// A class with only a `compareTo` of its own type and no generic `Comparable`.
pub fn covariant_compare_to(abstract_class: bool) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .filter(|visit| {
                crate::domain::checks::jnodes::modifiers(visit)
                    .iter()
                    .any(|m| m == "abstract")
                    == abstract_class
            })
            .map(|visit| visit.node)
            .filter(|class| {
                superclass(class).is_none()
                    && crate::domain::checks::jnodes::kid(class, "typeParameters").is_none()
                    && !implements_generic_comparable(class)
            })
            .filter(|class| declares_covariant_only(class))
            .map(|class| Hit::at(class.span))
            .collect()
    })
}
