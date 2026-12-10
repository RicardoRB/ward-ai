//! The fields a class declares, as the flow of its methods sees them.

use super::names::identifier_of;
use super::syntax::{all_of, first_of, parts, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// A field: its name, written type, whether it is final and its initializer.
#[derive(Debug, Clone)]
pub(super) struct Field {
    pub(super) name: String,
    pub(super) type_name: String,
    pub(super) is_final: bool,
    pub(super) initializer: Option<SyntaxNode>,
}

/// The fields of the enclosing types followed by those of `type_node`.
pub(super) fn merged(outer: &[Field], type_node: &SyntaxNode) -> Vec<Field> {
    let mut fields = outer.to_vec();
    fields.extend(of(type_node));
    fields
}

pub(super) fn of(type_node: &SyntaxNode) -> Vec<Field> {
    let mut found = Vec::new();
    if let Some(body) = first_of(&parts(type_node), "classBody") {
        for member in all_of(&parts(body), "classBodyDeclaration") {
            member_fields(member, &mut found);
        }
    }
    found
}

fn member_fields(member: &SyntaxNode, found: &mut Vec<Field>) {
    let Some(field) = descendant(member, "fieldDeclaration", 2) else {
        return;
    };
    let is_final = all_of(&parts(member), "modifier")
        .into_iter()
        .any(|m| text(m) == "final");
    let inner = parts(field);
    let (Some(ty), Some(declarators)) = (
        first_of(&inner, "typeType"),
        first_of(&inner, "variableDeclarators"),
    ) else {
        return;
    };
    for declarator in all_of(&parts(declarators), "variableDeclarator") {
        let declarator_parts = parts(declarator);
        if let Some(id) = first_of(&declarator_parts, "variableDeclaratorId") {
            found.push(Field {
                name: identifier_of(Some(id)).map(text).unwrap_or_default(),
                type_name: text(ty),
                is_final,
                initializer: first_of(&declarator_parts, "variableInitializer").cloned(),
            });
        }
    }
}

fn descendant<'a>(node: &'a SyntaxNode, kind: &str, depth: usize) -> Option<&'a SyntaxNode> {
    for child in parts(node) {
        if child.kind == kind {
            return Some(child);
        }
        if let Some(deeper) = (depth > 1)
            .then(|| descendant(child, kind, depth - 1))
            .flatten()
        {
            return Some(deeper);
        }
    }
    None
}
