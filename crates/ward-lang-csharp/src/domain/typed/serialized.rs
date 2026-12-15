//! What the rules on serialized types share: the attributes a type or a member is written with,
//! the names a field or property declaration declares, and whether a property keeps its own value.
//! The attributes are read as written, without their namespace and without the `Attribute` suffix.

use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::FieldRef;

/// The node kinds the rules on serialized types ask facts for.
pub(super) const KINDS: &[&str] = &["class_declaration", "struct_declaration"];

/// Whether one of the attributes `written` is `name`, in or out of its namespace.
pub(super) fn has_attribute(written: &[String], name: &str) -> bool {
    written.iter().any(|attribute| attribute.rsplit('.').next() == Some(name))
}

/// The names a `field_declaration` or a `property_declaration` declares.
pub(super) fn declared_names(body: &SyntaxNode) -> Vec<String> {
    match body.kind.as_str() {
        "field_declaration" => child(body, "variable_declarators").into_iter().flat_map(|list| children(list, "variable_declarator")).map(name_text).collect(),
        "property_declaration" => child(body, "member_name").map(name_text).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// The field or property fact called `name`.
pub(super) fn field_named<'t>(fields: &'t [FieldRef], name: &str) -> Option<&'t FieldRef> {
    fields.iter().find(|field| field.name == name)
}

/// Whether the declaration stores a value of its own: a field, or a property written `{ get; set; }`.
pub(super) fn stores_value(body: &SyntaxNode) -> bool {
    if body.kind == "field_declaration" {
        return true;
    }
    let accessors: Vec<&SyntaxNode> = child(body, "property_body").into_iter().flat_map(|list| children(list, "accessor_declaration")).collect();
    body.kind == "property_declaration" && !accessors.is_empty() && accessors.iter().all(|a| child(a, "accessor_body").is_some_and(|b| text(b) == ";"))
}

/// The attributes of a member declaration, as written and without the `Attribute` suffix.
pub(super) fn attribute_names(declaration: &SyntaxNode) -> Vec<String> {
    children(declaration, "attributes")
        .flat_map(|attributes| children(attributes, "attribute_section"))
        .flat_map(|section| child(section, "attribute_list").into_iter().flat_map(|list| children(list, "attribute")))
        .filter_map(|attribute| child(attribute, "attribute_name").map(text))
        .map(|written| written.strip_suffix("Attribute").filter(|rest| !rest.is_empty()).map_or(written.clone(), str::to_owned))
        .collect()
}
