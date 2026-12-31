//! Whether a file gives the name of a library type a meaning of its own, so that a match of the
//! name alone proves nothing about the library.
use super::support::all_descendants;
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
    all_descendants(root)
        .into_iter()
        .filter_map(|node| {
            let declares = |id: &SyntaxNode| id.kind == "variableDeclaratorId" && text(id) == name;
            let named = match node.kind.as_str() {
                "formalParameter" => node.children.iter().any(declares),
                "localVariableDeclaration" | "fieldDeclaration" => all_descendants(node)
                    .iter()
                    .any(|n| n.kind == "variableDeclarator" && n.children.first().is_some_and(declares)),
                _ => false,
            };
            let ty = node.children.iter().find(|c| c.kind == "typeType").filter(|_| named)?;
            Some(simple_type(&text(ty)))
        })
        .collect()
}

fn simple_type(written: &str) -> String {
    if written.ends_with(']') {
        return "[]".to_owned();
    }
    let raw = written.split('<').next().unwrap_or(written);
    raw.rsplit('.').next().unwrap_or(raw).to_owned()
}
