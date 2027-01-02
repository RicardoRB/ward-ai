//! The types a file declares, by the names its code writes: the top-level ones, the member types of
//! a type and the local classes of a block.
use crate::domain::checks::jnodes::name;
use ward_analysis_api::domain::ir::SyntaxNode;

const TYPE_KINDS: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];

/// The nodes that only wrap a declaration.
const WRAPPERS: [&str; 7] = [
    "typeDeclaration",
    "classBodyDeclaration",
    "interfaceBodyDeclaration",
    "annotationTypeElementDeclaration",
    "memberDeclaration",
    "interfaceMemberDeclaration",
    "annotationTypeElementRest",
];

const BODIES: [&str; 5] = [
    "classBody",
    "interfaceBody",
    "recordBody",
    "annotationTypeBody",
    "enumBodyDeclarations",
];

/// The type declaration that `holder` wraps, when it wraps one.
fn declared_type(holder: &SyntaxNode) -> Option<&SyntaxNode> {
    holder.children.iter().find_map(|child| {
        if TYPE_KINDS.contains(&child.kind.as_str()) {
            Some(child)
        } else if WRAPPERS.contains(&child.kind.as_str()) || child.kind == "localTypeDeclaration" {
            declared_type(child)
        } else {
            None
        }
    })
}

/// The member declarations of a type, each with the node that holds its modifiers.
pub(super) fn body_holders(declaration: &SyntaxNode) -> Vec<&SyntaxNode> {
    declaration
        .children
        .iter()
        .filter(|child| BODIES.contains(&child.kind.as_str()))
        .flat_map(|body| body.children.iter())
        .filter(|child| WRAPPERS.contains(&child.kind.as_str()))
        .collect()
}

/// The type named `wanted` among those that `holders` declare.
fn among<'a>(
    holders: impl IntoIterator<Item = &'a SyntaxNode>,
    wanted: &str,
) -> Option<&'a SyntaxNode> {
    holders
        .into_iter()
        .filter_map(declared_type)
        .find(|declaration| name(declaration) == wanted)
}

/// The top-level type of the file named `wanted`.
pub(super) fn top_type<'a>(root: &'a SyntaxNode, wanted: &str) -> Option<&'a SyntaxNode> {
    among(
        root.children.iter().filter(|c| c.kind == "typeDeclaration"),
        wanted,
    )
}

/// The member type of `declaration` named `wanted`.
pub(super) fn member_type<'a>(declaration: &'a SyntaxNode, wanted: &str) -> Option<&'a SyntaxNode> {
    among(body_holders(declaration), wanted)
}

/// The local type named `wanted` that a statement of `block` declares.
pub(super) fn local_type<'a>(block: &'a SyntaxNode, wanted: &str) -> Option<&'a SyntaxNode> {
    among(
        block
            .children
            .iter()
            .flat_map(|statement| statement.children.iter())
            .filter(|c| c.kind == "localTypeDeclaration"),
        wanted,
    )
}
