//! Methods named like `hashCode` that are not it.
use crate::domain::checks::node_readers::only;
use crate::domain::checks::jsyntax::{
    name_of, parameter_count,
};
use crate::domain::checks::finder_checks::{Find, Hit};
use ward_analysis_engine::domain::check::text;

/// A method named like `hashCode` that does not return `int` or takes parameters.
pub const SUSPICIOUS_HASH_CODE_NAME: Find = |root, _| {
    only("methodDeclaration", root)
        .into_iter()
        .filter(|method| {
            name_of(method).eq_ignore_ascii_case("hashcode")
                && parameter_count(method) == 0
                && method.children.first().is_none_or(|ret| text(ret) != "int")
        })
        .map(|method| Hit::at(method.span))
        .collect()
};
