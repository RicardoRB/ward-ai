//! The changes of a schema of the base against the same schema of the revision.

mod access;
mod composition;
mod enums;
mod header_type;
mod keyword;
mod limit;
mod required;
mod type_changes;

use super::DocumentPair;
use crate::domain::document::{DocNode, OpenApiDocument};
use std::collections::HashSet;

/// Which way a change hurts: a request that got stricter, or a response that got looser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Clients send data: a narrower schema rejects what they send.
    Request,
    /// Servers send data: a wider schema returns what clients do not expect.
    Response,
}

/// The two documents a schema pair comes from, and the direction of the comparison.
pub struct SchemaSides<'a> {
    base: &'a OpenApiDocument,
    revision: &'a OpenApiDocument,
    direction: Direction,
}

impl<'a> SchemaSides<'a> {
    /// The sides of `pair` compared in `direction`.
    #[must_use]
    pub fn new(pair: &'a DocumentPair, direction: Direction) -> Self {
        Self {
            base: &pair.base,
            revision: &pair.revision,
            direction,
        }
    }

    /// The child of a base schema at `key`, with references followed.
    #[must_use]
    pub fn before(&self, schema: &DocNode, key: &str) -> Option<DocNode> {
        schema.get(key).map(|child| self.base.resolve(child).clone())
    }

    /// The child of a revised schema at `key`, with references followed.
    #[must_use]
    pub fn after(&self, schema: &DocNode, key: &str) -> Option<DocNode> {
        schema.get(key).map(|child| self.revision.resolve(child).clone())
    }

    /// Whether the request direction is compared.
    #[must_use]
    pub fn request(&self) -> bool {
        self.direction == Direction::Request
    }

    /// The direction of the comparison.
    #[must_use]
    pub fn direction(&self) -> Direction {
        self.direction
    }

    /// Whether the revised document is OpenAPI 3.1 or later.
    #[must_use]
    pub fn revision_is_version31(&self) -> bool {
        self.revision.is_version31()
    }
}

/// A breaking change of one schema against its base.
#[derive(Debug, Clone)]
pub struct SchemaChange {
    /// The check id without its location, such as `max-set`.
    pub kind: String,
    /// The node of the revision the finding points at.
    pub at: DocNode,
}

impl SchemaChange {
    /// A change of `kind` at `at`.
    #[must_use]
    pub fn new(kind: impl Into<String>, at: &DocNode) -> Self {
        Self {
            kind: kind.into(),
            at: at.clone(),
        }
    }
}

/// A schema of the base and the schema at the same place in the revision.
pub struct Pair {
    /// The schema of the base.
    pub base: DocNode,
    /// The schema of the revision.
    pub revision: DocNode,
}

/// Compares a schema of the base with the same schema of the revision.
pub struct SchemaDiff;

impl SchemaDiff {
    /// The changes of the schema itself, not of what lies below it.
    #[must_use]
    pub fn root(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
        let mut changes = limit::changes(sides, base, revision);
        changes.extend(keyword::changes(sides, base, revision));
        changes.extend(type_changes::changes(sides, base, revision));
        changes.extend(enums::changes(sides, base, revision));
        changes.extend(header_type::changes(sides, base, revision));
        changes.extend(composition::changes(sides, base, revision));
        changes
    }

    /// The changes of every schema below the root: its properties, items and extra properties.
    #[must_use]
    pub fn below(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
        Self::nested(sides, base, revision)
            .iter()
            .flat_map(|pair| Self::root(sides, &pair.base, &pair.revision))
            .collect()
    }

    /// The required-property changes of the root and of every schema below it.
    #[must_use]
    pub fn required(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
        let mut changes = required::changes(sides, base, revision);
        for pair in Self::nested(sides, base, revision) {
            changes.extend(required::changes(sides, &pair.base, &pair.revision));
        }
        changes
    }

    /// The pairs of schemas below the root: properties, items and extra properties.
    #[must_use]
    pub fn nested(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Vec<Pair> {
        let mut seen = HashSet::new();
        let mut pairs = Vec::new();
        collect(sides, base, revision, &mut seen, &mut pairs);
        pairs
    }
}

fn collect(
    sides: &SchemaSides,
    base: &DocNode,
    revision: &DocNode,
    seen: &mut HashSet<DocNode>,
    pairs: &mut Vec<Pair>,
) {
    if !seen.insert(base.clone()) {
        return;
    }
    for key in ["items", "additionalProperties"] {
        add(sides, sides.before(base, key), sides.after(revision, key), seen, pairs);
    }
    let Some(properties) = base.get("properties") else {
        return;
    };
    for property in &properties.entries {
        let after = revision
            .get("properties")
            .and_then(|kept| kept.get(&property.key))
            .map(|node| sides.revision.resolve(node).clone());
        let before = Some(sides.base.resolve(&property.value).clone());
        add(sides, before, after, seen, pairs);
    }
}

fn add(
    sides: &SchemaSides,
    base: Option<DocNode>,
    revision: Option<DocNode>,
    seen: &mut HashSet<DocNode>,
    pairs: &mut Vec<Pair>,
) {
    if let (Some(base), Some(revision)) = (base, revision) {
        pairs.push(Pair {
            base: base.clone(),
            revision: revision.clone(),
        });
        collect(sides, &base, &revision, seen, pairs);
    }
}
