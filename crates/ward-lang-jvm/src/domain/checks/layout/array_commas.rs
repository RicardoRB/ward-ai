//! The trailing comma of an array initializer.
use crate::domain::checks::node_readers::{only};
use crate::domain::tree_shapes::BRACKETED_PARTS;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};

/// An array initializer closed on its own line without a trailing comma.
pub fn array_trailing_comma(always_demand: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for initializer in only("arrayInitializer", root) {
            let children = &initializer.children;
            if children.len() < BRACKETED_PARTS {
                continue;
            }
            let close = &children[children.len() - 1];
            let last = &children[children.len() - 2];
            if close.kind != "'}'" || last.kind == "','" || last.kind == "'{'" {
                continue;
            }
            if always_demand || close.span.start_line() > last.span.end_line() {
                hits.push(Hit::at(close.span));
            }
        }
        hits
    })
}
