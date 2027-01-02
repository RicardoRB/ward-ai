//! `oas3-schema`: the document, as written, follows the schema of its OpenAPI version.
use super::{OpenApiFinding, findings};
use crate::domain::document::{DocNode, OpenApiDocument};
use crate::domain::schema::{
    BundledSchemas, Dialect, DocumentSchemaMessages, JsonSchemaValidator, Pointers,
};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("oas3-schema", oas3_schema),
];

/// Validates the entry file against the bundled schema of its OpenAPI version.
pub(super) fn oas3_schema(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let schema = if document.is_version31() {
        BundledSchemas::oas31()
    } else {
        BundledSchemas::oas30()
    };
    let Some(schema) = schema else {
        return Vec::new();
    };
    let resolver = BundledSchemas::resolver();
    let Ok(errors) = JsonSchemaValidator::new(Dialect::Draft2020, true, &resolver)
        .validate(&schema, document.root())
    else {
        return Vec::new();
    };
    DocumentSchemaMessages::format(&errors, document.root())
        .into_iter()
        .map(|message| {
            findings::at(&closest(document.root(), &message.path), format!("{}.", message.text))
        })
        .collect()
}

/// The node at `path` of the document as written, or the deepest one that exists.
fn closest(root: &DocNode, path: &[String]) -> DocNode {
    let mut current = root.clone();
    for key in path {
        match Pointers::child(&current, key) {
            Some(next) => current = next,
            None => break,
        }
    }
    current
}
