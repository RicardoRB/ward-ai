//! `equals` methods that overload instead of override.
use crate::domain::checks::jnodes::{
    is_object, kid, methods_of, name, parameter_types,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

const CLASS: &str = "classDeclaration";

/// An `equals` method whose parameters make it an overload of `Object.equals`.
pub fn suspicious_equals_name() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == members::METHOD)
            .into_iter()
            .map(|v| v.node)
            .filter(|method| name(method) == "equals")
            .filter(|method| {
                let types = parameter_types(method);
                types.len() == 1 && !is_object(&types[0])
            })
            .map(|method| Hit::at(method.span))
            .collect()
    })
}

/// An `equals(T)` of a type that has no `equals(Object)`.
pub fn covariant_equals() -> FindBoxed {
    const TYPES: [&str; 3] = [CLASS, "enumDeclaration", "recordDeclaration"];
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| TYPES.contains(&k)) {
            let equals: Vec<&SyntaxNode> = methods_of(visit.node)
                .into_iter()
                .filter(|m| name(m) == "equals" && parameter_types(m).len() == 1)
                .collect();
            if !equals.iter().any(|m| is_object(&parameter_types(m)[0])) {
                hits.extend(
                    equals
                        .into_iter()
                        .map(|m| Hit::at(kid(m, "identifier").unwrap_or(m).span)),
                );
            }
        }
        hits
    })
}
