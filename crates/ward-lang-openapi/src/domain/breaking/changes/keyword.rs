//! The keywords whose appearance narrows a request or whose disappearance widens a response, and
//! the keywords whose value changing breaks both.
use super::{SchemaChange, SchemaSides};
use crate::domain::breaking::same_nodes;
use crate::domain::document::{DocNode, Kind};

/// A keyword and the names of the checks for it appearing and for it disappearing.
struct Presence {
    keyword: &'static str,
    added: &'static str,
    removed: &'static str,
    counts: fn(&DocNode) -> bool,
}

fn any(_: &DocNode) -> bool {
    true
}

fn object(node: &DocNode) -> bool {
    node.kind == Kind::Object
}

fn truthy(node: &DocNode) -> bool {
    node.text == "true"
}

const fn presence(
    keyword: &'static str,
    added: &'static str,
    removed: &'static str,
    counts: fn(&DocNode) -> bool,
) -> Presence {
    Presence {
        keyword,
        added,
        removed,
        counts,
    }
}

const PRESENCE: [Presence; 16] = [
    presence("multipleOf", "multiple-of-set", "multiple-of-unset", any),
    presence("uniqueItems", "unique-items-set", "unique-items-unset", truthy),
    presence("pattern", "pattern-added", "pattern-removed", any),
    presence("enum", "became-enum", "became-not-enum", any),
    presence("const", "const-added", "const-removed", any),
    presence("contains", "contains-added", "contains-removed", any),
    presence("contentSchema", "content-schema-added", "content-schema-removed", any),
    presence("dependentRequired", "dependent-required-added", "dependent-required-removed", any),
    presence("dependentSchemas", "dependent-schema-added", "dependent-schema-removed", any),
    presence("if", "if-added", "if-removed", any),
    presence("then", "then-added", "then-removed", any),
    presence("else", "else-added", "else-removed", any),
    presence("patternProperties", "pattern-property-added", "pattern-property-removed", any),
    presence("propertyNames", "property-names-added", "property-names-removed", any),
    presence("unevaluatedItems", "unevaluated-items-added", "unevaluated-items-removed", object),
    presence(
        "unevaluatedProperties",
        "unevaluated-properties-added",
        "unevaluated-properties-removed",
        object,
    ),
];

/// A keyword and the name of the check for its value changing.
const CHANGED: [(&str, &str); 5] = [
    ("const", "const-changed"),
    ("multipleOf", "multiple-of-changed"),
    ("dependentRequired", "dependent-required-changed"),
    ("contentEncoding", "content-encoding-changed"),
    ("contentMediaType", "content-media-type-changed"),
];

/// The keyword changes of one schema pair.
pub fn changes(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
    let appeared = PRESENCE
        .iter()
        .filter_map(|row| appearance(sides, base, revision, row));
    let changed = CHANGED
        .iter()
        .filter_map(|(keyword, kind)| differs(base, revision, keyword, kind));
    appeared.chain(changed).collect()
}

fn appearance(
    sides: &SchemaSides,
    base: &DocNode,
    revision: &DocNode,
    row: &Presence,
) -> Option<SchemaChange> {
    let before = base.get(row.keyword).filter(|node| (row.counts)(node));
    let after = revision.get(row.keyword).filter(|node| (row.counts)(node));
    if sides.request() && before.is_none() {
        return after.map(|node| SchemaChange::new(row.added, node));
    }
    if !sides.request() && after.is_none() && before.is_some() {
        return Some(SchemaChange::new(row.removed, revision));
    }
    None
}

fn differs(base: &DocNode, revision: &DocNode, keyword: &str, kind: &str) -> Option<SchemaChange> {
    let (before, after) = (base.get(keyword)?, revision.get(keyword)?);
    (!same_nodes::equal(before, after)).then(|| SchemaChange::new(kind, after))
}
