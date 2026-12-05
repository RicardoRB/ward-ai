//! Reads the members of a Java class body.
use ward_analysis_api::domain::ir::SyntaxNode;

/// The kind of a class body.
pub const CLASS_BODY: &str = "classBody";
/// The kind of a method declaration.
pub const METHOD: &str = "methodDeclaration";
/// The kind of a field declaration.
pub const FIELD: &str = "fieldDeclaration";
/// The kind of a constructor declaration.
pub const CONSTRUCTOR: &str = "constructorDeclaration";
/// The kind of a member of a class body.
pub const MEMBER: &str = "classBodyDeclaration";
const DECLARATION: &str = "memberDeclaration";

/// The members of a class body.
#[must_use]
pub fn members(class_body: &SyntaxNode) -> Vec<&SyntaxNode> {
    class_body
        .children
        .iter()
        .filter(|child| child.kind == MEMBER)
        .collect()
}

/// The body of a class declaration.
#[must_use]
pub fn body(class: &SyntaxNode) -> Option<&SyntaxNode> {
    class.children.iter().find(|child| child.kind == CLASS_BODY)
}

/// The declaration a member wraps.
#[must_use]
pub fn declaration(member: &SyntaxNode) -> Option<&SyntaxNode> {
    member
        .children
        .iter()
        .find(|child| child.kind == DECLARATION)
        .and_then(|wrapper| wrapper.children.first())
}

/// The declaration a member wraps, or the member itself when it wraps none.
#[must_use]
pub fn declaration_of(member: &SyntaxNode) -> &SyntaxNode {
    declaration(member).unwrap_or(member)
}
