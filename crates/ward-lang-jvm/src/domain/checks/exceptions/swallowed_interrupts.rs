//! Swallowed `InterruptedException`.
use crate::domain::checks::node_readers::shadowed;
use crate::domain::checks::jnodes::{
    kid, kids, name,
};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_engine::domain::check::{text, visits};

// ---- catching what must be kept ----

/// A catch of `InterruptedException` that neither throws nor sets the interrupt flag again.
pub fn interrupted_exception_swallowed() -> FindBoxed {
    Box::new(|root, _| {
        if shadowed(root, "InterruptedException", "java.lang.InterruptedException") {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "catchClause") {
            let Some(types) = kid(visit.node, "catchType") else {
                continue;
            };
            let catches = kids(types, "qualifiedName")
                .into_iter()
                .any(|t| matches!(text(t).as_str(), "InterruptedException" | "java.lang.InterruptedException"));
            let Some(block) = kid(visit.node, "block") else {
                continue;
            };
            let inside = all_descendants(block);
            let rethrows = inside
                .iter()
                .any(|n| n.kind == "statement" && n.children.first().is_some_and(|c| c.kind == "'throw'"));
            let restores = inside.iter().any(|n| n.kind == "methodCall" && name(n) == "interrupt");
            if catches && !rethrows && !restores {
                hits.push(Hit::at(types.span));
            }
        }
        hits
    })
}
