//! `oas3-valid-schema-example`: the example and default of a schema fit the schema.
use super::example_checks::{self, ExampleChecks};
use super::{OpenApiFinding, fields, nodes};
use crate::domain::document::{Kind, OpenApiDocument};
use crate::domain::schema::Relax;
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("oas3-valid-schema-example", valid_schema_example),
];

const SHAPE: [&str; 6] = ["enum", "type", "format", "$ref", "properties", "items"];

/// Checks the `example` and the `default` of every schema that has one.
pub(super) fn valid_schema_example(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let mut checks = ExampleChecks::new(document);
    for located in nodes::resolved(document, document.root()) {
        let node = located.node;
        if located.key != "properties"
            && example_checks::inside(&located.path, true)
            && node.kind == Kind::Object
            && (node.get("example").is_some() || node.get("default").is_some())
            && SHAPE.iter().any(|key| node.get(key).is_some_and(fields::truthy))
        {
            for field in ["example", "default"] {
                if let Some(value) = node.get(field) {
                    checks.validate(node, value, field, Relax::None);
                }
            }
        }
    }
    checks.into_findings()
}
