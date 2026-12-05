//! The values an enum lists: a request lost one, a response gained one.
use super::{SchemaChange, SchemaSides};
use crate::domain::breaking::same_nodes;
use crate::domain::document::DocNode;

/// The enum changes of one schema pair.
pub fn changes(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
    [
        enum_values(sides, base, revision),
        extensible_enum(sides, base, revision),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn enum_values(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Option<SchemaChange> {
    let (before, after) = (base.get("enum")?, revision.get("enum")?);
    if sides.request() && lacks(after, before) {
        return Some(SchemaChange::new("enum-value-removed", after));
    }
    (!sides.request() && lacks(before, after)).then(|| SchemaChange::new("enum-value-added", after))
}

/// A value of `x-extensible-enum` that a request no longer lists.
fn extensible_enum(
    sides: &SchemaSides,
    base: &DocNode,
    revision: &DocNode,
) -> Option<SchemaChange> {
    let (before, after) = (base.get("x-extensible-enum")?, revision.get("x-extensible-enum")?);
    (sides.request() && lacks(after, before))
        .then(|| SchemaChange::new("x-extensible-enum-value-removed", after))
}

/// Whether `outer` lacks a value of `inner`.
fn lacks(outer: &DocNode, inner: &DocNode) -> bool {
    inner
        .items
        .iter()
        .any(|value| outer.items.iter().all(|other| !same_nodes::equal(value, other)))
}
