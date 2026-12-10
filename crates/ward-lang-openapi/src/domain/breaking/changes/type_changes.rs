//! What a schema accepts: its type, whether it is nullable, and whether it became `false`.
use super::{SchemaChange, SchemaSides};
use crate::domain::document::DocNode;
use std::collections::HashSet;

const NULL: &str = "null";
const INTEGER: &str = "integer";
const NUMBER: &str = "number";

/// The type changes of one schema pair.
pub fn changes(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
    [
        type_change(sides, base, revision),
        nullable_change(sides, base, revision),
        false_schema(sides, base, revision),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn type_change(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Option<SchemaChange> {
    let before = types(base);
    let after = types(revision);
    if before.is_empty() || after.is_empty() {
        return None;
    }
    let at = revision.get("type").unwrap_or(revision);
    if sides.request() {
        return (!covers(&after, &before)).then(|| SchemaChange::new("type-changed", at));
    }
    if covers(&before, &after) {
        return None;
    }
    let kind = if covers(&after, &before) {
        "type-generalized"
    } else {
        "type-changed"
    };
    Some(SchemaChange::new(kind, at))
}

/// Whether every type of `inner` is accepted by one of `outer`.
fn covers(outer: &HashSet<String>, inner: &HashSet<String>) -> bool {
    inner
        .iter()
        .all(|kind| outer.contains(kind) || (kind == INTEGER && outer.contains(NUMBER)))
}

/// The types a schema names, without `null`.
fn types(schema: &DocNode) -> HashSet<String> {
    let mut found = HashSet::new();
    if let Some(node) = schema.get("type") {
        if node.is_scalar() {
            found.insert(node.text.clone());
        } else {
            found.extend(node.items.iter().map(|item| item.text.clone()));
        }
    }
    found.remove(NULL);
    found
}

fn is_nullable(schema: &DocNode) -> bool {
    let flagged = schema.get("nullable").is_some_and(|node| node.text == "true");
    let listed = schema
        .get("type")
        .is_some_and(|node| !node.is_scalar() && node.items.iter().any(|item| item.text == NULL));
    flagged || listed
}

fn nullable_change(
    sides: &SchemaSides,
    base: &DocNode,
    revision: &DocNode,
) -> Option<SchemaChange> {
    let before = is_nullable(base);
    let after = is_nullable(revision);
    if sides.request() && before && !after {
        return Some(SchemaChange::new("became-not-nullable", revision));
    }
    (!sides.request() && !before && after).then(|| SchemaChange::new("became-nullable", revision))
}

fn false_schema(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Option<SchemaChange> {
    let before = is_false(base);
    let after = is_false(revision);
    if sides.request() {
        return (!before && after).then(|| SchemaChange::new("schema-became-false", revision));
    }
    let kind = if before { "schema-became-not-false" } else { "schema-became-false" };
    (before != after).then(|| SchemaChange::new(kind, revision))
}

fn is_false(schema: &DocNode) -> bool {
    schema.is_scalar() && schema.text == "false"
}
