//! Reads of a stream reader in a loop, each of which takes the chunk after the one before. A
//! reader is told by its declaration from `getReader()`, never by its name.

use crate::domain::syntax::{leaf_text, leaves};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The variables of a file that are stream readers in every declaration.
pub(super) struct Readers {
    named: BTreeMap<String, bool>,
}

fn words(node: &SyntaxNode) -> Vec<&str> {
    leaves(node).into_iter().map(leaf_text).collect()
}

impl Readers {
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let mut readers = Self { named: BTreeMap::new() };
        readers.declarations(root);
        readers
    }

    fn declarations(&mut self, node: &SyntaxNode) {
        if node.kind == "variableDeclaration"
            && let [name, .., value] = node.children.as_slice()
        {
            let reader = matches!(words(value).as_slice(), [.., ".", "getReader", "(", ")"]);
            *self.named.entry(words(name).concat()).or_insert(true) &= reader;
        }
        node.children.iter().for_each(|child| self.declarations(child));
    }

    /// Whether `node` is `await reader.read(..)`.
    pub(super) fn awaits_read(&self, node: &SyntaxNode) -> bool {
        let [_, value] = node.children.as_slice() else {
            return false;
        };
        matches!(words(value).as_slice(), [reader, ".", "read", "(", ..] if self.named.get(*reader) == Some(&true))
    }
}
