//! The named parts of an operation: its parameters, responses and headers.
use super::operation_index::Op;
use crate::domain::document::{DocNode, Entry, OpenApiDocument};

/// Parameters by `in:name` in the order they were first declared.
#[derive(Debug, Default)]
pub struct Params {
    items: Vec<(String, DocNode)>,
}

impl Params {
    fn put(&mut self, key: String, value: DocNode) {
        match self.items.iter_mut().find(|(name, _)| *name == key) {
            Some(slot) => slot.1 = value,
            None => self.items.push((key, value)),
        }
    }

    /// The parameter at `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&DocNode> {
        self.items.iter().find(|(name, _)| name == key).map(|(_, node)| node)
    }

    /// Whether a parameter has `key`.
    #[must_use]
    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// The keys and parameters in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &DocNode)> {
        self.items.iter().map(|(key, node)| (key.as_str(), node))
    }
}

/// The parameters of an operation by `in:name`; an operation's win over its path's.
#[must_use]
pub fn parameters(document: &OpenApiDocument, operation: &Op) -> Params {
    let mut all = declared(document, &operation.path_item);
    for (key, node) in declared(document, &operation.node).items {
        all.put(key, node);
    }
    all
}

/// The parameters one object declares, by `in:name`.
#[must_use]
pub fn declared(document: &OpenApiDocument, owner: &DocNode) -> Params {
    let mut params = Params::default();
    let items = owner.get("parameters").map_or(&[][..], |node| node.items.as_slice());
    for parameter in items {
        let resolved = document.resolve(parameter);
        let key = format!(
            "{}:{}",
            resolved.string("in").unwrap_or(""),
            resolved.string("name").unwrap_or("")
        );
        params.put(key, resolved.clone());
    }
    params
}

/// The entries of the object at `key` of `owner`, references followed.
#[must_use]
pub fn entries(document: &OpenApiDocument, owner: &DocNode, key: &str) -> Vec<Entry> {
    owner
        .get(key)
        .map_or_else(Vec::new, |node| document.resolve(node).entries.clone())
}

/// The value of the entry `name` of the object at `key` of `owner`, not resolved.
#[must_use]
pub fn entry(document: &OpenApiDocument, owner: &DocNode, key: &str, name: &str) -> Option<DocNode> {
    entries(document, owner, key)
        .into_iter()
        .find(|entry| entry.key == name)
        .map(|entry| entry.value)
}
