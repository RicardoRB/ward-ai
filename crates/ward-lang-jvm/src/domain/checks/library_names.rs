//! What a written type or annotation name stands for: a type of a library only when the file's
//! qualifier or imports say so, and a class of the file by the scope it is written in.

use crate::domain::checks::jnodes::{kid, name};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const TYPE_DECLARATIONS: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "annotationTypeDeclaration",
    "enumDeclaration",
    "recordDeclaration",
];

/// Whether `written`, such as `Entity`, `@a.b.Entity(..)` or a parameter type, names a type of one
/// of `packages`: written with the package, imported from it by name or on demand. A simple name
/// that the file declares, or that no import brings, is a type of the project.
#[must_use]
pub fn from_packages(root: &SyntaxNode, written: &str, packages: &[&str]) -> bool {
    let bare = written.strip_prefix('@').unwrap_or(written);
    let bare = bare.split(['(', '<']).next().unwrap_or(bare);
    if let Some((package, _)) = bare.rsplit_once('.') {
        return packages.contains(&package);
    }
    let imports = imports(root);
    let single = imports.iter().find_map(|(path, on_demand)| {
        path.rsplit_once('.').filter(|(_, last)| !on_demand && *last == bare).map(|(package, _)| package.to_owned())
    });
    if let Some(package) = single {
        return packages.contains(&package.as_str());
    }
    let declared = visits(root, &|kind| TYPE_DECLARATIONS.contains(&kind)).iter().any(|v| name(v.node) == bare);
    !declared && imports.iter().any(|(path, on_demand)| *on_demand && packages.contains(&path.as_str()))
}

/// The imported names of a file that are not static, each with whether it is on demand.
fn imports(root: &SyntaxNode) -> Vec<(String, bool)> {
    visits(root, &|kind| kind == "importDeclaration")
        .into_iter()
        .filter(|v| kid(v.node, "'static'").is_none())
        .filter_map(|v| Some((text(kid(v.node, "qualifiedName")?), kid(v.node, "'*'").is_some())))
        .collect()
}

/// The classes of a file, each with the classes around it, so a name is read where it is written.
pub struct LocalClasses<'a> {
    classes: Vec<(&'a SyntaxNode, Vec<&'a SyntaxNode>)>,
}

impl<'a> LocalClasses<'a> {
    #[must_use]
    pub fn of(root: &'a SyntaxNode) -> Self {
        let classes = visits(root, &|kind| kind == "classDeclaration")
            .into_iter()
            .map(|visit| (visit.node, enclosing(&visit.ancestors)))
            .collect();
        Self { classes }
    }

    /// The class of the file that `written`, such as `Base` or `Outer.Base<T>`, names at a place
    /// with these ancestors: the member of the innermost class around it that declares the name,
    /// else the top-level class.
    #[must_use]
    pub fn resolve(&self, ancestors: &[&'a SyntaxNode], written: &str) -> Option<&'a SyntaxNode> {
        let around = enclosing(ancestors);
        let bare = written.split('<').next().unwrap_or(written);
        let mut parts = bare.split('.');
        let first = parts.next()?;
        let mut found = (0..=around.len()).rev().find_map(|depth| self.member(&around[..depth], first))?;
        for part in parts {
            let mut chain = self.classes.iter().find(|(class, _)| std::ptr::eq(*class, found))?.1.clone();
            chain.push(found);
            found = self.member(&chain, part)?;
        }
        Some(found)
    }

    fn member(&self, chain: &[&SyntaxNode], wanted: &str) -> Option<&'a SyntaxNode> {
        self.classes
            .iter()
            .find(|(class, around)| {
                name(class) == wanted && around.len() == chain.len() && around.iter().zip(chain).all(|(a, b)| std::ptr::eq(*a, *b))
            })
            .map(|(class, _)| *class)
    }
}

fn enclosing<'a>(ancestors: &[&'a SyntaxNode]) -> Vec<&'a SyntaxNode> {
    ancestors.iter().filter(|a| a.kind == "classDeclaration").copied().collect()
}
