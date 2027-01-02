//! `@Assisted` parameters that cannot be told apart.
use crate::domain::checks::jnodes::{
    kid, kids,
};
use crate::domain::checks::supertypes::{annotation_name, annotations};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

// ---- assisted-parameters ----

fn type_of(parameter: &SyntaxNode) -> String {
    kid(parameter, "typeType").map(text).unwrap_or_default()
}

fn assisted_key(parameter: &SyntaxNode) -> String {
    annotations(parameter)
        .into_iter()
        .find(|a| annotation_name(a) == "Assisted")
        .map(|a| format!("{}|{}", text(a), type_of(parameter)))
        .unwrap_or_default()
}

/// The second of two `@Assisted` parameters with the same type and value.
pub fn assisted_parameters() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "formalParameters") {
            let mut parameters = kids(visit.node, "formalParameter");
            for rest in kids(visit.node, "formalParameterList") {
                parameters.extend(kids(rest, "formalParameter"));
            }
            let mut seen = BTreeSet::new();
            for parameter in parameters {
                let key = assisted_key(parameter);
                if !key.is_empty() && !seen.insert(key) {
                    hits.push(Hit::with(parameter.span, type_of(parameter)));
                }
            }
        }
        hits
    })
}
