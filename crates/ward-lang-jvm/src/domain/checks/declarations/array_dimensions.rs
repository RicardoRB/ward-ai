//! Array dimensions and the package of a declaration.
use crate::domain::checks::node_readers::{has, declared_ids};
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::visits;

/// An array declared with dimensions both on its type and after its name, as in `int[] a[]`.
pub fn mixed_array_dimensions() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| matches!(k, "fieldDeclaration" | "localVariableDeclaration" | "formalParameter"))
            .into_iter()
            .map(|v| v.node)
            .filter(|d| kid(d, "typeType").is_some_and(|t| has(t, "'['")))
            .flat_map(declared_ids)
            .filter(|id| has(id, "'['"))
            .map(|id| Hit::at(id.span))
            .collect()
    })
}

/// A source file that declares a type and no package.
pub fn default_package() -> FindBoxed {
    Box::new(|root, _| {
        if root.kind != "compilationunit" || has(root, "packageDeclaration") {
            return Vec::new();
        }
        kid(root, "typeDeclaration").map(|t| Hit::at(t.span)).into_iter().collect()
    })
}
