//! Whether the type that holds a piece of code can have a subclass.
use super::jnodes::holder_modifiers;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Whether the innermost type around a node, given its ancestors from the root, can have no
/// subclass: a final class, a record, an enum or an anonymous class body. An unknown shape counts
/// as open.
#[must_use]
pub fn cannot_be_subclassed(ancestors: &[&SyntaxNode]) -> bool {
    for (at, node) in ancestors.iter().enumerate().rev() {
        match node.kind.as_str() {
            "enumBodyDeclarations" | "enumDeclaration" | "recordBody" | "recordDeclaration" => return true,
            "interfaceBody" | "annotationTypeBody" => return false,
            "classBody" => return closed_body(&ancestors[..at]),
            _ => {}
        }
    }
    false
}

/// Whether the class whose body follows `above` can have no subclass.
fn closed_body(above: &[&SyntaxNode]) -> bool {
    match above.last().map(|owner| owner.kind.as_str()) {
        Some("classCreatorRest" | "enumConstant") => true,
        Some("classDeclaration") => declared_final(&above[..above.len() - 1]),
        _ => false,
    }
}

/// Whether the declaration that holds a `classDeclaration` writes `final`: the modifiers stand
/// beside it, or beside the `memberDeclaration` around it.
fn declared_final(above: &[&SyntaxNode]) -> bool {
    above
        .iter()
        .rev()
        .take(2)
        .any(|holder| holder_modifiers(holder).iter().any(|word| word == "final"))
}
