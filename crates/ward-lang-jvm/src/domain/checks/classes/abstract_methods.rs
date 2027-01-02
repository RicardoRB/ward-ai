//! Empty methods of abstract classes.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{
    kid, members_of,
    modifiers,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::{text, visits};

const CLASS: &str = "classDeclaration";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// A method of an abstract class whose body does nothing.
pub fn empty_method_in_abstract_class() -> FindBoxed {
    let trivial = pattern("^\\{;*(?:return(?:null|0|\"\");)?;*}$");
    Box::new(move |root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .filter(|visit| modifiers(visit).iter().any(|m| m == "abstract"))
            .flat_map(|visit| members_of(visit.node))
            .map(|m| m.node)
            .filter(|node| node.kind == members::METHOD)
            .filter(|method| {
                kid(method, "methodBody")
                    .and_then(|body| kid(body, "block"))
                    .is_some_and(|block| trivial.is_whole_match(&text(block)))
            })
            .map(|method| Hit::at(method.span))
            .collect()
    })
}
