//! Top-level types not named after their file.
use crate::domain::checks::jnodes::{kids, name};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};

/// A top-level type that is not named after its source file.
pub fn type_name_mismatch() -> FindBoxed {
    const TYPES: [&str; 4] = [
        "classDeclaration",
        "interfaceDeclaration",
        "enumDeclaration",
        "recordDeclaration",
    ];
    Box::new(|root, unit| {
        let file = unit.path().rsplit('/').next().unwrap_or("");
        let base = file.strip_suffix(".java").unwrap_or(file);
        if base.is_empty() {
            return Vec::new();
        }
        let declared: Vec<_> = kids(root, "typeDeclaration")
            .into_iter()
            .flat_map(|declaration| {
                declaration
                    .children
                    .iter()
                    .filter(|c| TYPES.contains(&c.kind.as_str()))
                    .map(move |c| (declaration, name(c)))
            })
            .collect();
        // The type that carries the file name is the main one; its helper types may be named as they like.
        if declared.iter().any(|(_, found)| found == base) {
            return Vec::new();
        }
        declared
            .into_iter()
            .map(|(declaration, found)| Hit::with(declaration.span, found))
            .collect()
    })
}
