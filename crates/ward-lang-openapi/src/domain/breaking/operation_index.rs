//! The operations of one document by path and method, and the pairs both documents have.
use super::DocumentPair;
use crate::domain::document::{DocNode, OpenApiDocument};
use std::collections::HashMap;

/// One operation of a document, with its path item and operation object resolved.
#[derive(Debug, Clone)]
pub struct Op {
    /// The path key, such as `/pets`.
    pub path: String,
    /// The upper-case HTTP method.
    pub method: String,
    /// The path item the operation is in.
    pub path_item: DocNode,
    /// The operation object.
    pub node: DocNode,
}

/// The operations of one document by path and method. Paths that differ only in the names of their
/// parameters are the same path, as in oasdiff.
pub struct OperationIndex {
    operations: Vec<Op>,
    by_key: HashMap<String, usize>,
    paths: HashMap<String, DocNode>,
}

impl OperationIndex {
    /// Indexes the operations of `document`; the first of two equal keys wins.
    #[must_use]
    pub fn new(document: &OpenApiDocument) -> Self {
        let parts = document.parts();
        let mut paths = HashMap::new();
        for path in parts.paths() {
            paths.entry(normalize(&path.key)).or_insert_with(|| path.value.clone());
        }
        let mut operations = Vec::new();
        let mut by_key = HashMap::new();
        for operation in parts.operations() {
            let op = Op {
                path: operation.path.to_owned(),
                method: operation.method.to_uppercase(),
                path_item: operation.path_item.clone(),
                node: operation.node.clone(),
            };
            by_key.entry(key(&op.path, &op.method)).or_insert_with(|| {
                operations.push(op);
                operations.len() - 1
            });
        }
        Self {
            operations,
            by_key,
            paths,
        }
    }

    /// The operations in file order.
    #[must_use]
    pub fn all(&self) -> &[Op] {
        &self.operations
    }

    /// The operation with the same method on the same path as `other`, if any.
    #[must_use]
    pub fn counterpart(&self, other: &Op) -> Option<&Op> {
        self.by_key
            .get(&key(&other.path, &other.method))
            .map(|index| &self.operations[*index])
    }

    /// The value of the path entry written like `path` here, if any.
    #[must_use]
    pub fn path(&self, path: &str) -> Option<&DocNode> {
        self.paths.get(&normalize(path))
    }
}

fn key(path: &str, method: &str) -> String {
    format!("{method} {}", normalize(path))
}

/// Replaces every `{name}` with `{}`.
fn normalize(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        match rest[open..].find('}') {
            Some(close) => {
                out.push_str("{}");
                rest = &rest[open + close + 1..];
            }
            None => {
                out.push('{');
                rest = &rest[open + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The results of `check` on each operation of the base and its counterpart in the revision.
pub fn each<T>(pair: &DocumentPair, mut check: impl FnMut(&Op, &Op) -> Vec<T>) -> Vec<T> {
    let revision = OperationIndex::new(&pair.revision);
    let mut results = Vec::new();
    for base in OperationIndex::new(&pair.base).all() {
        if let Some(now) = revision.counterpart(base) {
            results.extend(check(base, now));
        }
    }
    results
}
