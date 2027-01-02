//! `oas3-valid-media-example`: the examples of a media type, header or parameter fit.
use super::example_checks::{self, ExampleChecks};
use super::{OpenApiFinding, fields, findings, nodes};
use crate::domain::document::{DocNode, Entry, Kind, OpenApiDocument};
use crate::domain::schema::Relax;
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("oas3-valid-media-example", valid_media_example),
];

const EXAMPLE: &str = "example";
const EXAMPLES: &str = "examples";

/// Checks the example, or else the examples, of every node that has a schema.
pub(super) fn valid_media_example(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let mut checks = ExampleChecks::new(document);
    for located in nodes::resolved(document, document.root()) {
        let node = located.node;
        let schema = node.get("schema").filter(|schema| fields::truthy(schema));
        let has_examples = node.get(EXAMPLE).is_some()
            || node.get(EXAMPLES).is_some_and(fields::truthy);
        if let Some(schema) = schema
            && example_checks::inside(&located.path, false)
            && node.kind == Kind::Object
            && has_examples
        {
            media(&mut checks, node, schema, example_checks::relax(&located.path));
        }
    }
    checks.into_findings()
}

fn media(checks: &mut ExampleChecks<'_>, node: &DocNode, schema: &DocNode, relax: Relax) {
    if let Some(single) = node.get(EXAMPLE) {
        checks.validate(schema, single, EXAMPLE, relax);
        return;
    }
    if let Some(examples) = node.get(EXAMPLES).filter(|examples| examples.kind == Kind::Object) {
        for entry in &examples.entries {
            keyed(checks, schema, entry, relax);
        }
    }
}

fn keyed(checks: &mut ExampleChecks<'_>, schema: &DocNode, entry: &Entry, relax: Relax) {
    let example = &entry.value;
    if example.kind != Kind::Object || example.get("externalValue").is_some() {
        return;
    }
    match example.get("value") {
        Some(value) => checks.validate(schema, value, "value", relax),
        None => checks.add(findings::at(example, missing(&entry.key))),
    }
}

/// Spectral prints a numeric key in brackets.
fn missing(key: &str) -> String {
    let name = if key.chars().all(|c| c.is_ascii_digit()) {
        format!("[{key}]")
    } else {
        key.to_owned()
    };
    format!("\"{name}.value\" property must exist")
}
