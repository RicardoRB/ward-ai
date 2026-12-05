//! Reports an exported name that no file of the project imports, as knip reports unused exports
//! (values) or unused exported types. Exports of entry files are not reported, as knip does by
//! default. A namespace import (`import * as ns`) uses every export.
//!
//! shortcut: a name counts as used when any file imports that name from anywhere, so an export
//! imported under the same name from another module is not reported; upgrade by resolving each
//! import to the file it names.
//!
//! shortcut: a CommonJS export assigned as `exports.name = ...` is not read as an export, so it is
//! never reported; upgrade by reading those member assignments as knip's CommonJS support does.

use super::reported;
use crate::domain::project::entries::entry_paths;
use crate::domain::project::identifier_counts;
use crate::domain::project::imports::imported_members;
use crate::domain::project::modules::{ModuleFacts, Symbol, scan};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const NAMESPACE: &str = "*";
const TYPE_KEYWORDS: [&str; 2] = ["type", "interface"];

/// The check of unused exported values, or of unused exported types; `{value}` of the message is
/// the export name.
#[derive(Debug, Clone)]
pub struct UnusedExportCheck {
    message: String,
    types: bool,
}

impl UnusedExportCheck {
    /// The check with its message; `types` reports unused exported types instead of values.
    #[must_use]
    pub const fn new(message: String, types: bool) -> Self {
        Self { message, types }
    }

    fn is_unused(
        &self,
        export: &Symbol,
        facts: &ModuleFacts,
        names: &BTreeMap<String, usize>,
        imported: &BTreeSet<String>,
    ) -> bool {
        is_type(facts.kind_of(&export.name)) == self.types
            && !imported.contains(&export.name)
            && !(self.types && named_again_in(names, &export.name))
    }

    fn unused_in(
        &self,
        path: &str,
        tree: &SyntaxNode,
        imported: &BTreeSet<String>,
    ) -> Vec<ProjectMatch> {
        let facts = scan(tree);
        let names = identifier_counts(tree);
        facts
            .exports
            .iter()
            .filter(|export| self.is_unused(export, &facts, &names, imported))
            .map(|export| reported(path, export.span, &self.message, &export.name))
            .collect()
    }
}

impl ProjectCheck for UnusedExportCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        self.project_with_files(trees, &ProjectFiles::empty())
    }

    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        let imported: BTreeSet<String> = trees.values().flat_map(imported_members).collect();
        if imported.contains(NAMESPACE) {
            return Vec::new();
        }
        let entries = entry_paths(files, &trees.keys().cloned().collect());
        trees
            .iter()
            .filter(|(path, _)| !entries.contains(*path))
            .flat_map(|(path, tree)| self.unused_in(path, tree, &imported))
            .collect()
    }
}

/// Whether a type is named again in its own file, past its declaration, as knip counts a type that
/// the file itself refers to as used.
fn named_again_in(names: &BTreeMap<String, usize>, name: &str) -> bool {
    names.get(name).copied().unwrap_or(0) > 1
}

fn is_type(keyword: Option<&str>) -> bool {
    keyword.is_some_and(|keyword| TYPE_KEYWORDS.contains(&keyword))
}
