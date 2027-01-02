//! Injection and scope annotations in the wrong place.
use crate::domain::checks::node_readers::{classes};
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{
    annotation_texts, members_of,
};
use crate::domain::checks::jsyntax::annotations_of;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// A member annotated `@Inject` in a class whose constructor is annotated `@Inject` too.
pub fn inject_on_member_and_constructor() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in classes(root) {
            let all = members_of(class);
            let injected = |holder: &SyntaxNode| annotations_of(holder).contains("Inject");
            let constructor = all
                .iter()
                .any(|m| m.node.kind == members::CONSTRUCTOR && injected(m.holder));
            if constructor {
                hits.extend(
                    all.iter()
                        .filter(|m| m.node.kind != members::CONSTRUCTOR && injected(m.holder))
                        .map(|m| Hit::at(m.node.span)),
                );
            }
        }
        hits
    })
}

/// A scope annotation on a parameter, or on a member that is also injected.
pub fn misplaced_scope() -> FindBoxed {
    let scope = pattern(
        "^@(?:[\\w.]*\\.)?(?:Singleton|Reusable|SessionScoped|RequestScoped|ApplicationScoped)\\b",
    );
    let inject = pattern("^@(?:[\\w.]*\\.)?Inject\\b");
    Box::new(move |root, _| {
        visits(root, &|k| k == "formalParameter" || k == members::MEMBER)
            .into_iter()
            .filter(|visit| {
                let annotations = annotation_texts(visit.node);
                let scoped = annotations.iter().any(|a| scope.is_match(a));
                let injected = annotations.iter().any(|a| inject.is_match(a));
                scoped && (visit.node.kind == "formalParameter" || injected)
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}
