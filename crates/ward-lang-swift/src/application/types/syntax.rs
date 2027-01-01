//! The walk of a Swift tree for the type facts, as `SwiftTypeSyntax` and `SwiftNodes` read it: each
//! node with its enclosing type scope, its parent's kind, and whether it is local or inside an
//! extension body.
use crate::domain::checks::trees::{child, text_of};
use ward_analysis_api::domain::ir::SyntaxNode;

pub(super) const TYPE_IDENTIFIER: &str = "type_identifier";
const TYPE_DECLARATIONS: [&str; 4] = ["class_declaration", "struct_declaration", "enum_declaration", "protocol_declaration"];
const NAME_KINDS: [&str; 4] = ["class_name", "struct_name", "enum_name", "protocol_name"];
const LOCAL_BODIES: [&str; 3] = ["code_block", "function_declaration", "closure_expression"];
const TYPE_KINDS: [&str; 3] = [TYPE_IDENTIFIER, "type_", "array_type"];

/// A node of the walk.
pub(super) struct Visit<'a> {
    pub node: &'a SyntaxNode,
    pub scope: String,
    pub parent_kind: &'a str,
    pub local: bool,
    pub in_extension: bool,
}

/// Every node of `root` in document order.
pub(super) fn visits(root: &SyntaxNode) -> Vec<Visit<'_>> {
    let mut found = Vec::new();
    collect(root, String::new(), "", false, false, &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, scope: String, parent_kind: &'a str, local: bool, in_extension: bool, found: &mut Vec<Visit<'a>>) {
    let inner = if is_type_declaration(&node.kind) { name_of(node).map_or_else(|| scope.clone(), |name| qualify(&scope, &name)) } else { scope.clone() };
    let nested_local = local || LOCAL_BODIES.contains(&node.kind.as_str());
    let nested_extension = in_extension || node.kind == "extension_body";
    found.push(Visit { node, scope, parent_kind, local, in_extension });
    for child in &node.children {
        collect(child, inner.clone(), &node.kind, nested_local, nested_extension, found);
    }
}

pub(super) fn is_type_declaration(kind: &str) -> bool {
    TYPE_DECLARATIONS.contains(&kind)
}

/// The name of a type declaration: the first name node, without entering a body.
pub(super) fn name_of(declaration: &SyntaxNode) -> Option<String> {
    find_name(declaration).map(text_of)
}

fn find_name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    for child in &node.children {
        if NAME_KINDS.contains(&child.kind.as_str()) {
            return Some(child);
        }
        if !child.kind.ends_with("_body")
            && let Some(nested) = find_name(child)
        {
            return Some(nested);
        }
    }
    None
}

pub(super) fn qualify(scope: &str, name: &str) -> String {
    if scope.is_empty() { name.to_owned() } else { format!("{scope}.{name}") }
}

/// Whether the visit is a type identifier inside another, a later segment of a dotted name.
pub(super) fn is_chained(visit: &Visit<'_>) -> bool {
    visit.parent_kind == TYPE_IDENTIFIER
}

/// `first` qualified by `scope` and by each scope enclosing it, innermost first.
pub(super) fn enclosing_names(scope: &str, first: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut current = scope;
    loop {
        names.push(qualify(current, first));
        if current.is_empty() {
            return names;
        }
        current = current.rfind('.').map_or("", |dot| &current[..dot]);
    }
}

/// The segments of a dotted type identifier, or none when a segment has no name.
pub(super) fn path_of(identifier: &SyntaxNode) -> Vec<String> {
    let mut path = Vec::new();
    let mut current = Some(identifier);
    while let Some(node) = current {
        let Some(name) = child(node, "type_name") else {
            return Vec::new();
        };
        path.push(text_of(name));
        current = child(node, TYPE_IDENTIFIER);
    }
    path
}

/// The type identifiers named by the inheritance clauses directly under `node`.
pub(super) fn inherited_types(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut types = Vec::new();
    for clause in node.children.iter().filter(|c| c.kind == "type_inheritance_clause") {
        collect_identifiers(clause, &mut types);
    }
    types
}

fn collect_identifiers<'a>(node: &'a SyntaxNode, types: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if child.kind == TYPE_IDENTIFIER {
            types.push(child);
        } else {
            collect_identifiers(child, types);
        }
    }
}

/// The first child that is a type, a type wrapper or an array type.
pub(super) fn type_child(node: &SyntaxNode) -> Option<&SyntaxNode> {
    node.children.iter().find(|c| TYPE_KINDS.contains(&c.kind.as_str()))
}

pub(super) fn has_child(node: &SyntaxNode, kind: &str) -> bool {
    child(node, kind).is_some()
}

/// The outermost descendants of `node` with `kind`, in order.
pub(super) fn outermost<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if child.kind == kind {
            found.push(child);
        } else {
            found.extend(outermost(child, kind));
        }
    }
    found
}
