//! The declared type of a simple name that a method or a constructor declares: its parameters and
//! locals. The syntax tree does not bind names, so the nearest declaration of the name in the
//! enclosing callable wins.
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// The type text of `name` at a node with these ancestors, or empty when unknown.
#[must_use]
pub fn declared_type(name: &str, ancestors: &[&SyntaxNode]) -> String {
    ancestors
        .iter()
        .rev()
        .find_map(|ancestor| inside(ancestor).remove(name))
        .unwrap_or_default()
}

fn inside(ancestor: &SyntaxNode) -> BTreeMap<String, String> {
    let mut types = BTreeMap::new();
    if ancestor.kind != "methodDeclaration" && ancestor.kind != "constructorDeclaration" {
        return types;
    }
    for node in all_descendants(ancestor) {
        if node.kind == "formalParameter" || node.kind == "localVariableDeclaration" {
            let ty = node
                .children
                .iter()
                .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
                .map(text)
                .unwrap_or_default();
            for id in all_descendants(node)
                .into_iter()
                .filter(|n| n.kind == "variableDeclaratorId")
            {
                types.insert(text(id), ty.clone());
            }
        }
    }
    types
}
