//! The required properties of an object schema: new ones in a request, lost ones in a response.
use super::access;
use super::{SchemaChange, SchemaSides};
use crate::domain::breaking::lifecycle;
use crate::domain::document::DocNode;

/// The required-property changes of one object schema pair.
pub fn changes(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
    if !sides.request() {
        return lost(base, revision);
    }
    let mut changes = added(base, revision);
    if !sides.revision_is_version31() {
        changes.extend(access::writable(base, revision));
    }
    changes
}

/// The properties the revision requires and the base did not.
fn added(base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
    let mut changes = Vec::new();
    for name in required(revision) {
        if !listed(base, &name.text) {
            let existed = property(base, &name.text).is_some();
            let with_default = property(revision, &name.text)
                .is_some_and(|node| node.get("default").is_some());
            let kind = format!(
                "{}{}",
                if existed { "became-required" } else { "new-required" },
                if with_default { "-with-default" } else { "" }
            );
            changes.push(SchemaChange::new(kind, name));
        }
    }
    changes
}

/// The properties the base required and the revision does not.
fn lost(base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
    let mut changes = Vec::new();
    for name in required(base) {
        if listed(revision, &name.text) {
            continue;
        }
        if property(revision, &name.text).is_some() {
            changes.push(SchemaChange::new("became-optional", revision));
        } else if !property(base, &name.text).is_some_and(lifecycle::deprecated) {
            // a property removed after being deprecated is the sunset rules' business
            changes.push(SchemaChange::new("required-removed", revision));
        }
    }
    changes.extend(access::write_only(base, revision));
    changes
}

/// The names a schema lists in `required`.
pub fn required(schema: &DocNode) -> &[DocNode] {
    schema.get("required").map_or(&[], |node| node.items.as_slice())
}

fn listed(schema: &DocNode, name: &str) -> bool {
    required(schema).iter().any(|item| item.text == name)
}

fn property<'a>(schema: &'a DocNode, name: &str) -> Option<&'a DocNode> {
    schema.get("properties").and_then(|properties| properties.get(name))
}
