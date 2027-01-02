//! Whether a file gives the name of a library type a meaning of its own, so that a match of the
//! name alone proves nothing about the library.
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const TYPE_DECLARATIONS: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];

/// Whether the file declares a type `name`, or imports one of that name from outside `packages`.
#[must_use]
pub fn redefines(root: &SyntaxNode, name: &str, packages: &[&str]) -> bool {
    all_descendants(root).into_iter().any(|node| {
        if TYPE_DECLARATIONS.contains(&node.kind.as_str()) {
            return node.children.iter().find(|c| c.kind == "identifier").is_some_and(|c| text(c) == name);
        }
        node.kind == "importDeclaration"
            && node
                .children
                .iter()
                .find(|c| c.kind == "qualifiedName")
                .map(text)
                .and_then(|path| path.rsplit_once('.').map(|(package, last)| last == name && !packages.contains(&package)))
                .unwrap_or(false)
    })
}

/// The simple names of the types that the variables called `name` in the file are declared with,
/// an array as `[]`.
#[must_use]
pub fn declared_types(root: &SyntaxNode, name: &str) -> Vec<String> {
    typed_names(root).into_iter().filter(|(declared, _)| declared == name).map(|(_, ty)| ty).collect()
}

/// Every variable that a parameter, a local or a field declaration of the file names, each once for
/// a declaration, with the simple name of its type there.
#[must_use]
pub fn typed_names(root: &SyntaxNode) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for node in all_descendants(root) {
        let id = |id: &&SyntaxNode| id.kind == "variableDeclaratorId";
        let names: BTreeSet<String> = match node.kind.as_str() {
            "formalParameter" => node.children.iter().filter(id).map(text).collect(),
            "localVariableDeclaration" | "fieldDeclaration" => all_descendants(node)
                .into_iter()
                .filter(|n| n.kind == "variableDeclarator")
                .filter_map(|n| n.children.first().filter(id).map(text))
                .collect(),
            _ => continue,
        };
        let Some(ty) = node.children.iter().find(|c| c.kind == "typeType") else {
            continue;
        };
        let ty = simple_type(&text(ty));
        pairs.extend(names.into_iter().map(|name| (name, ty.clone())));
    }
    pairs
}

fn simple_type(written: &str) -> String {
    if written.ends_with(']') {
        return "[]".to_owned();
    }
    let raw = written.split('<').next().unwrap_or(written);
    raw.rsplit('.').next().unwrap_or(raw).to_owned()
}
