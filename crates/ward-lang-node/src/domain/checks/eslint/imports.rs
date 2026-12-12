//! The eslint check of import declarations that name the same module twice.

use super::tree::{child_of, has_child, leaf_text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// What two imports of one module must share to be merged: the module, whether the import is
/// type-only, whether it is a namespace import (`import * as ns`), which cannot be merged with
/// named imports, and whether it is a type-only default import (`import type X from`), which
/// TypeScript cannot merge with a type-only named import either.
type Key = (String, bool, bool, bool);

fn key_of(statement: &SyntaxNode) -> Option<Key> {
    let block = child_of(statement, "importFromBlock")?;
    let module = leaf_text(child_of(block, "importFrom")?.children.last()?);
    let type_only = has_child(block, "typeOnlyModifier");
    let default = child_of(block, "importNamespace").is_some_and(|namespace| !has_child(namespace, "'*'"));
    Some((
        module.trim_matches(['"', '\'']).to_owned(),
        type_only,
        child_of(block, "importNamespace").is_some_and(|namespace| has_child(namespace, "'*'")),
        type_only && default,
    ))
}

fn collect(node: &SyntaxNode, seen: &mut BTreeSet<Key>, matches: &mut Vec<RuleMatch>, message: &str) {
    if node.kind == "importStatement" {
        if let Some(key) = key_of(node)
            && !seen.insert(key)
        {
            matches.push(RuleMatch::at(node.span, message));
        }
        return;
    }
    for child in &node.children {
        collect(child, seen, matches, message);
    }
}

/// Reports an import of a module that an earlier import of the file already names, like ESLint
/// `no-duplicate-imports`. A side-effect import, a type-only import and a namespace import are
/// kept apart, because they cannot be merged with the others.
#[derive(Debug, Clone)]
pub struct DuplicateImportsCheck {
    message: String,
}

impl DuplicateImportsCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for DuplicateImportsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        collect(root, &mut BTreeSet::new(), &mut matches, &self.message);
        matches
    }
}
