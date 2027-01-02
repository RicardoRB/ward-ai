//! Constructors that do not call their superclass.
use crate::domain::checks::node_readers::{classes};
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{
    kid, members_of,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::text;

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// A constructor of a class with `extends` whose body does not start with `this(` or `super(`.
pub fn call_super_in_constructor() -> FindBoxed {
    let invocation = pattern("^\\{(?:this|super)\\(.*");
    Box::new(move |root, _| {
        classes(root)
            .into_iter()
            .filter(|class| kid(class, "'extends'").is_some())
            .flat_map(members_of)
            .map(|m| m.node)
            .filter(|node| node.kind == members::CONSTRUCTOR)
            .filter(|node| !kid(node, "block").is_some_and(|b| invocation.is_whole_match(&text(b))))
            .map(|node| Hit::at(node.span))
            .collect()
    })
}
