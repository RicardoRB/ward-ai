//! `serialization-attribute-missing`: an externally visible class or struct whose only base is
//! `ISerializable` and which does not carry `[Serializable]`. The runtime recognises a type as
//! serializable only through the attribute, even when the type writes its own routine. A type with
//! another base is left out, because that base decides whether the type may be serialized.

use super::tree::{TypeDecl, type_declarations};
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("serialization-attribute-missing", serializable_interface_without_attribute),
];

const KINDS: &[&str] = &["class_declaration", "struct_declaration"];

pub(crate) fn serializable_interface_without_attribute(root: &SyntaxNode) -> Vec<Span> {
    let attributed = attributed_types(root);
    type_declarations(root).into_iter().filter(|d| d.externally_visible && KINDS.contains(&d.node.kind.as_str()) && only_base_is_serializable_interface(d) && !attributed.contains(&d.node.span)).map(|d| d.name_span()).collect()
}

fn only_base_is_serializable_interface(decl: &TypeDecl<'_>) -> bool {
    let Some(base) = child(decl.node, "class_base") else { return false };
    let bases: Vec<String> = children(base, "base_type").map(text).collect();
    matches!(bases.as_slice(), [only] if only.rsplit('.').next() == Some("ISerializable"))
}

/// The spans of the declarations that carry `[Serializable]`, in or out of its namespace.
fn attributed_types(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    collect(root, &mut found);
    found
}

fn collect(node: &SyntaxNode, found: &mut Vec<Span>) {
    if matches!(node.kind.as_str(), "type_declaration" | "member_declaration") && has_serializable(node) {
        let declaration = node.children.iter().flat_map(|c| c.children.iter().chain(c.children.iter().flat_map(|g| g.children.iter()))).find(|c| c.kind.ends_with("_declaration") && c.kind != "member_declaration");
        found.extend(declaration.map(|d| d.span));
    }
    node.children.iter().for_each(|c| collect(c, found));
}

fn has_serializable(node: &SyntaxNode) -> bool {
    let sections = children(node, "attributes").flat_map(|attributes| children(attributes, "attribute_section"));
    let names = sections.flat_map(|section| child(section, "attribute_list").into_iter().flat_map(|list| children(list, "attribute"))).filter_map(|attribute| child(attribute, "attribute_name")).map(text);
    names.map(|written| written.trim_end_matches("Attribute").to_owned()).any(|written| written.rsplit('.').next() == Some("Serializable"))
}
