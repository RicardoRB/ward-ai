//! How many imports a file has.
use crate::domain::checks::node_readers::only;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};

fn static_import_count_inner(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        let count = root
            .children
            .iter()
            .filter(|c| {
                c.kind == "importDeclaration" && c.children.iter().any(|k| k.kind == "'static'")
            })
            .count();
        if count > max {
            vec![Hit::with(root.span, count.to_string())]
        } else {
            Vec::new()
        }
    })
}

/// More than `max` static imports in the file.
pub fn static_import_count_limit(max: usize) -> FindBoxed {
    static_import_count_inner(max)
}

/// A file with at least `minimum` imports.
pub fn import_count(minimum: usize) -> FindBoxed {
    Box::new(move |root, _| {
        only("compilationunit", root)
            .into_iter()
            .filter_map(|unit| {
                let count = unit
                    .children
                    .iter()
                    .filter(|c| c.kind == "importDeclaration")
                    .count();
                (count >= minimum).then(|| Hit::with(unit.span, count.to_string()))
            })
            .collect()
    })
}
