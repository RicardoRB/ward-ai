//! Reads a value of a document by JSON pointer.
use crate::domain::document::{DocNode, Kind};

/// Reads a value of a document by JSON pointer.
pub struct Pointers;

impl Pointers {
    /// The node at the pointer below `root`, or none when a segment does not exist.
    #[must_use]
    pub fn at(root: &DocNode, pointer: &str) -> Option<DocNode> {
        let Some(first) = pointer.chars().next() else {
            return Some(root.clone());
        };
        let mut current = root.clone();
        for raw in pointer[first.len_utf8()..].split('/') {
            current = Self::child(&current, &raw.replace("~1", "/").replace("~0", "~"))?;
        }
        Some(current)
    }

    /// The child of `node` named `key`, or at the index `key` of an array.
    #[must_use]
    pub fn child(node: &DocNode, key: &str) -> Option<DocNode> {
        if node.kind == Kind::Array && key.chars().all(|c| c.is_ascii_digit()) {
            node.at(key.parse().ok()?).cloned()
        } else {
            node.get(key).cloned()
        }
    }
}
