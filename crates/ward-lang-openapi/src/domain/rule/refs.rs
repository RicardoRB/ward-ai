//! The rules that read the document as written, before any reference is followed.
use super::{OpenApiFinding, fields, findings, nodes};
use crate::domain::document::{DocNode, Kind, OpenApiDocument, REF};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("array-items", array_items),
    ("no-ref-siblings", no_siblings),
];

/// `no-ref-siblings`: in OpenAPI 3.0 a `$ref` stands alone in its object.
pub(super) fn no_siblings(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    if document.is_version31() {
        return Vec::new();
    }
    nodes::raw(document.root())
        .into_iter()
        .map(|located| located.node)
        .filter(|node| node.kind == Kind::Object && node.get(REF).is_some())
        .flat_map(|node| node.entries.iter())
        .filter(|entry| entry.key != REF)
        .map(|entry| findings::at(&entry.value, "$ref must not be placed next to any other properties"))
        .collect()
}

/// `array-items`: a schema of `type: array` has `items`.
pub(super) fn array_items(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    nodes::raw(document.root())
        .into_iter()
        .map(|located| located.node)
        .filter(|node| is_array(document, node))
        .flat_map(|node| {
            fields::require_truthy(
                document,
                node,
                "Schemas with \"type: array\", require a sibling \"items\" field",
                &["items"],
            )
        })
        .collect()
}

fn is_array(document: &OpenApiDocument, node: &DocNode) -> bool {
    let Some(declared) = node.get("type").filter(|_| node.kind == Kind::Object) else {
        return false;
    };
    match declared.kind {
        Kind::String => declared.text == "array",
        Kind::Array => {
            document.is_version31() && declared.items.iter().any(|item| item.text == "array")
        }
        _ => false,
    }
}
