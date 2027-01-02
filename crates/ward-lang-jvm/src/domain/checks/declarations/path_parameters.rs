//! Parameters declared `Iterable<Path>`.
use crate::domain::checks::builtin_sources::pattern;
use crate::domain::checks::jnodes::{
    imported, kid, resolves,
};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::{text, visits};

/// A parameter declared `Iterable<Path>`.
pub fn iterable_path_parameter() -> FindBoxed {
    let simple = pattern("^(?:java\\.lang\\.)?Iterable<Path>$");
    let qualified = pattern("^(?:java\\.lang\\.)?Iterable<java\\.nio\\.file\\.Path>$");
    Box::new(move |root, _| {
        let known = resolves(&imported(root), "Path", "java.nio.file.Path");
        visits(root, &|k| k == "formalParameter")
            .into_iter()
            .filter_map(|visit| kid(visit.node, "typeType"))
            .filter(|ty| {
                let written = text(ty);
                qualified.is_whole_match(&written) || (known && simple.is_whole_match(&written))
            })
            .map(|ty| Hit::at(ty.span))
            .collect()
    })
}
