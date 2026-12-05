//! Declarations of a Java file as entries: a node with its modifiers, and the types they declare.

use super::syntax::{child, children, find, name_of, text};
use ward_analysis_api::domain::ir::SyntaxNode;

const TYPE_KINDS: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];
const BODIES: [&str; 4] = [
    "classBody",
    "interfaceBody",
    "recordBody",
    "enumBodyDeclarations",
];
const COMPACT: &str = "compactConstructorDeclaration";

/// A declaration with its modifiers: `outer` is the node whose span includes the modifiers.
#[derive(Clone)]
pub(super) struct Entry<'a> {
    pub outer: &'a SyntaxNode,
    pub modifiers: Vec<&'a SyntaxNode>,
    pub declaration: &'a SyntaxNode,
}

impl Entry<'_> {
    pub(super) fn name(&self) -> String {
        child(self.declaration, "identifier")
            .map(text)
            .unwrap_or_default()
    }

    /// Whether the modifiers hold the keyword `word` (an annotation is not a keyword).
    pub(super) fn has(&self, word: &str) -> bool {
        self.modifiers
            .iter()
            .filter(|m| find(m, "annotation").is_none())
            .any(|m| text(m) == word)
    }
}

pub(super) fn is_type(node: &SyntaxNode) -> bool {
    TYPE_KINDS.contains(&node.kind.as_str())
}

/// The entry of a top-level `typeDeclaration`.
pub(super) fn top_level(holder: &SyntaxNode) -> Option<Entry<'_>> {
    let declaration = holder.children.iter().find(|c| is_type(c))?;
    Some(Entry {
        outer: holder,
        modifiers: children(holder, "classOrInterfaceModifier"),
        declaration,
    })
}

/// The entries of the body of a type declaration.
pub(super) fn body_entries(type_node: &SyntaxNode) -> Vec<Entry<'_>> {
    type_node
        .children
        .iter()
        .filter(|c| BODIES.contains(&c.kind.as_str()))
        .flat_map(|body| body.children.iter())
        .filter_map(entry_of)
        .collect()
}

fn entry_of(member: &SyntaxNode) -> Option<Entry<'_>> {
    let modifiers = children(member, "modifier");
    if member.kind == COMPACT {
        return Some(Entry {
            outer: member,
            modifiers,
            declaration: member,
        });
    }
    if let Some(block) = child(member, "block") {
        return Some(Entry {
            outer: member,
            modifiers,
            declaration: block,
        });
    }
    let inner = member
        .children
        .iter()
        .find(|c| c.kind.ends_with("MemberDeclaration") || c.kind == "memberDeclaration")?;
    Some(Entry {
        outer: member,
        modifiers,
        declaration: inner.children.first()?,
    })
}

/// The names of the class variables a declaration lists.
pub(super) fn variable_names(declaration: &SyntaxNode) -> Vec<String> {
    child(declaration, "typeParameters")
        .map(|list| {
            children(list, "typeParameter")
                .into_iter()
                .map(name_of)
                .collect()
        })
        .unwrap_or_default()
}
