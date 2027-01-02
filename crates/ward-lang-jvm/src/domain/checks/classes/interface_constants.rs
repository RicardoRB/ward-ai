//! Interfaces that hold constants and no method.
use crate::domain::checks::node_readers::{only};
use crate::domain::checks::finder_checks::{Find, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;

fn interface_members(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    body.children
        .iter()
        .filter(|d| d.kind == "interfaceBodyDeclaration")
        .flat_map(|d| d.children.iter())
        .filter(|c| c.kind == "interfaceMemberDeclaration")
        .flat_map(|m| m.children.iter())
        .collect()
}

/// A constant declared in an interface that declares no method.
pub const CONSTANTS_IN_INTERFACE: Find = |root, _| {
    let mut hits = Vec::new();
    for body in only("interfaceBody", root) {
        let declared = interface_members(body);
        let has_method = declared.iter().any(|m| {
            m.kind == "interfaceMethodDeclaration" || m.kind == "genericInterfaceMethodDeclaration"
        });
        if !has_method {
            hits.extend(
                declared
                    .into_iter()
                    .filter(|m| m.kind == "constDeclaration")
                    .map(|m| Hit::at(m.span)),
            );
        }
    }
    hits
};
