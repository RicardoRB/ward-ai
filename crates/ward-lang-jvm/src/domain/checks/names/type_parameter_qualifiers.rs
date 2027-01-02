//! Types written through a type parameter.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::name;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::{text, visits};

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// A nested type written through a type parameter, such as `T.Inner`.
pub fn type_parameter_qualifier() -> FindBoxed {
    Box::new(|root, _| {
        let mut names: Vec<String> = visits(root, &|k| k == "typeParameter")
            .into_iter()
            .map(|v| name(v.node))
            .filter(|n| !n.is_empty())
            .collect();
        names.sort();
        names.dedup();
        if names.is_empty() {
            return Vec::new();
        }
        let quoted: Vec<String> = names.iter().map(|n| n.replace('.', "\\.")).collect();
        let qualified = pattern(&format!("^(?:{})\\.\\w", quoted.join("|")));
        visits(root, &|k| k == "classOrInterfaceType")
            .into_iter()
            .map(|v| v.node)
            .filter(|node| qualified.is_match(&text(node)))
            .map(|node| Hit::at(node.span))
            .collect()
    })
}
