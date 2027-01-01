//! The type declarations of a project by simple name: what each inherits or conforms to, and the
//! members of its body.
use super::trees::child;
use super::types::{declared_name, inherited};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The kinds of node that declare or extend a type. An actor is a class declaration.
pub const TYPES: [&str; 6] = [
    "class_declaration",
    "struct_declaration",
    "enum_declaration",
    "actor_declaration",
    "extension_declaration",
    "protocol_declaration",
];

/// Where the members of a type end: what stands below these belongs to a member or another type.
const MEMBER_BOUNDARIES: [&str; 4] = ["function_declaration", "closure_expression", "code_block", "getter_setter_block"];

/// Each type name, with the simple names every declaration and extension of it inherits.
pub type Supertypes = HashMap<String, HashSet<String>>;

/// The node that holds the name, the inherited types and the members of a declaration: an enum
/// keeps them one level down.
fn head(declaration: &SyntaxNode) -> &SyntaxNode {
    ["union_style_enum", "raw_value_style_enum"]
        .into_iter()
        .find_map(|kind| child(declaration, kind))
        .unwrap_or(declaration)
}

/// The simple name of the type that a node declares or extends, if it is a type declaration.
#[must_use]
pub fn type_name(node: &SyntaxNode) -> Option<String> {
    TYPES.contains(&node.kind.as_str()).then(|| declared_name(head(node))).flatten()
}

/// Every type declaration below `node`, nested ones included, in document order.
#[must_use]
pub fn type_declarations(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_types(node, &mut found);
    found
}

fn collect_types<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if TYPES.contains(&node.kind.as_str()) {
        found.push(node);
    }
    node.children.iter().for_each(|child| collect_types(child, found));
}

/// The members of one of `kinds` that a type declaration holds itself, conditional ones included.
#[must_use]
pub fn members<'a>(declaration: &'a SyntaxNode, kinds: &[&str]) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    collect_members(head(declaration), kinds, &mut found);
    found
}

fn collect_members<'a>(node: &'a SyntaxNode, kinds: &[&str], found: &mut Vec<&'a SyntaxNode>) {
    for part in &node.children {
        let kind = part.kind.as_str();
        if kinds.contains(&kind) {
            found.push(part);
        } else if !TYPES.contains(&kind) && !MEMBER_BOUNDARIES.contains(&kind) {
            collect_members(part, kinds, found);
        }
    }
}

/// What each type declaration of one file inherits, by type name.
pub type FileSupertypes = BTreeMap<String, BTreeSet<String>>;

/// What every type of the file inherits.
#[must_use]
pub fn file_supertypes(root: &SyntaxNode) -> FileSupertypes {
    let mut table = FileSupertypes::new();
    for declaration in type_declarations(root) {
        if let Some(name) = type_name(declaration) {
            table.entry(name).or_default().extend(inherited(head(declaration)));
        }
    }
    table
}

/// What every type of the project inherits, from what each file says.
pub fn supertypes<'a>(files: impl Iterator<Item = &'a FileSupertypes>) -> Supertypes {
    let mut table = Supertypes::new();
    for (name, inherits) in files.flatten() {
        table.entry(name.clone()).or_default().extend(inherits.iter().cloned());
    }
    table
}

/// A type and everything it inherits, through any number of protocols and superclasses.
#[must_use]
pub fn lineage(type_: &str, supertypes: &Supertypes) -> HashSet<String> {
    let mut seen = HashSet::new();
    let mut pending = vec![type_.to_owned()];
    while let Some(next) = pending.pop() {
        if !seen.contains(&next) {
            pending.extend(supertypes.get(&next).into_iter().flatten().cloned());
            seen.insert(next);
        }
    }
    seen
}
