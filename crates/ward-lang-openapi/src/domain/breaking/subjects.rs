//! Things with a lifecycle that both documents have: an operation, a parameter or a property.
use super::changes::{Direction, SchemaDiff, SchemaSides};
use super::named_parts;
use super::operation_index::{self, Op};
use super::schema_sites::{self, Site};
use super::{BreakingFinding, DocumentPair};
use crate::domain::document::DocNode;

/// A thing with a lifecycle that both documents have.
pub struct Subject {
    /// The node in the base document.
    pub base: DocNode,
    /// The node in the revised document.
    pub revision: DocNode,
    /// The upper-case method of the operation it belongs to.
    pub method: String,
    /// The path of the operation it belongs to.
    pub path: String,
    /// What it is, for a message.
    pub what: &'static str,
}

impl Subject {
    /// A finding of `id` at `at`.
    #[must_use]
    pub fn finding(&self, id: &str, at: &DocNode, message: &str) -> BreakingFinding {
        BreakingFinding::on(id, &self.method, &self.path, at, message)
    }
}

/// The operations both documents have.
#[must_use]
pub fn operations(pair: &DocumentPair) -> Vec<Subject> {
    operation_index::each(pair, |base, now| {
        vec![Subject {
            base: base.node.clone(),
            revision: now.node.clone(),
            method: now.method.clone(),
            path: now.path.clone(),
            what: "operation",
        }]
    })
}

/// The parameters both documents have, by place and name.
#[must_use]
pub fn parameters(pair: &DocumentPair) -> Vec<Subject> {
    operation_index::each(pair, |base, now| {
        let after = named_parts::parameters(&pair.revision, now);
        named_parts::parameters(&pair.base, base)
            .iter()
            .filter_map(|(key, before)| {
                after.get(key).map(|node| subject(now, before, node, "parameter"))
            })
            .collect()
    })
}

/// The properties below the request body schemas both documents have.
#[must_use]
pub fn request_properties(pair: &DocumentPair) -> Vec<Subject> {
    properties(pair, &schema_sites::request_bodies(pair), Direction::Request)
}

/// The properties below the response body schemas both documents have.
#[must_use]
pub fn response_properties(pair: &DocumentPair) -> Vec<Subject> {
    properties(pair, &schema_sites::response_bodies(pair), Direction::Response)
}

fn properties(pair: &DocumentPair, sites: &[Site], direction: Direction) -> Vec<Subject> {
    let sides = SchemaSides::new(pair, direction);
    let mut subjects = Vec::new();
    for site in sites {
        for nested in SchemaDiff::nested(&sides, &site.base, &site.revision) {
            subjects.push(subject(&site.operation, &nested.base, &nested.revision, "property"));
        }
    }
    subjects
}

fn subject(operation: &Op, base: &DocNode, revision: &DocNode, what: &'static str) -> Subject {
    Subject {
        base: base.clone(),
        revision: revision.clone(),
        method: operation.method.clone(),
        path: operation.path.clone(),
        what,
    }
}
