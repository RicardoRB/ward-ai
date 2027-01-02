//! Interfaces that describe no type.
use crate::domain::checks::jnodes::name;
use crate::domain::checks::jsyntax::types;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;

fn body_declarations(type_node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(body) = type_node
        .children
        .iter()
        .find(|c| c.kind == "classBody" || c.kind == "interfaceBody")
    else {
        return Vec::new();
    };
    body.children
        .iter()
        .filter(|w| w.kind == "classBodyDeclaration" || w.kind == "interfaceBodyDeclaration")
        .flat_map(|w| w.children.iter())
        .filter(|h| h.kind == "memberDeclaration" || h.kind == "interfaceMemberDeclaration")
        .flat_map(|h| h.children.iter())
        .map(|d| {
            if d.kind.starts_with("generic") {
                d.children.last().unwrap_or(d)
            } else {
                d
            }
        })
        .collect()
}

/// An interface that declares constants and no method, or nothing at all unless markers are allowed.
pub fn interface_is_type(allow_marker: bool) -> FindBoxed {
    Box::new(move |root, _| {
        types(root)
            .into_iter()
            .filter(|v| v.node.kind == "interfaceDeclaration")
            .filter(|v| {
                let declared = body_declarations(v.node);
                let method = declared
                    .iter()
                    .any(|d| d.kind.ends_with("MethodDeclaration"));
                let field = declared.iter().any(|d| d.kind == "constDeclaration");
                !method && (field || (!allow_marker && declared.is_empty()))
            })
            .map(|v| Hit::with(v.node.span, name(v.node)))
            .collect()
    })
}
