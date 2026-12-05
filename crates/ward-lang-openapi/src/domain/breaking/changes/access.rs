//! The read-only and write-only flags of the required properties of a schema.
use super::SchemaChange;
use super::required::required;
use crate::domain::document::DocNode;

/// The required properties of the revision that a request now has to send.
pub fn writable(base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
    required(revision)
        .iter()
        .filter(|name| flag(base, &name.text, "readOnly") && !flag(revision, &name.text, "readOnly"))
        .map(|_| SchemaChange::new("became-not-read-only", revision.get("properties").unwrap_or(revision)))
        .collect()
}

/// The required properties of the revision that stopped being readable.
pub fn write_only(base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
    required(revision)
        .iter()
        .filter(|name| !flag(base, &name.text, "writeOnly") && flag(revision, &name.text, "writeOnly"))
        .map(|_| SchemaChange::new("became-write-only", revision.get("properties").unwrap_or(revision)))
        .collect()
}

fn flag(schema: &DocNode, property: &str, flag: &str) -> bool {
    schema
        .get("properties")
        .and_then(|properties| properties.get(property))
        .and_then(|node| node.get(flag))
        .is_some_and(|node| node.text == "true")
}
