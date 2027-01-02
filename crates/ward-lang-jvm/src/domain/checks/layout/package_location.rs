//! `package-location`: a file whose directory does not end with the directory of its package.
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::text;

/// The package name when the file's directory does not end with it.
pub fn package_location() -> FindBoxed {
    Box::new(|root, unit| {
        let Some(name) = kid(root, "packageDeclaration").and_then(|declaration| kid(declaration, "qualifiedName")) else {
            return Vec::new();
        };
        let path = unit.path().replace('\\', "/");
        // a unit named without a directory says nothing about where the file lies
        let Some((directory, _)) = path.rsplit_once('/') else {
            return Vec::new();
        };
        let package = text(name);
        let wanted = package.replace('.', "/");
        if directory == wanted || directory.ends_with(&format!("/{wanted}")) {
            Vec::new()
        } else {
            vec![Hit::with(name.span, package)]
        }
    })
}
