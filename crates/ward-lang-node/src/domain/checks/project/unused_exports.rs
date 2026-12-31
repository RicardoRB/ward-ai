//! Reports an exported name that no file of the project imports, as knip reports unused exports
//! (values) or unused exported types. Exports of entry files are not reported, as knip does by
//! default, nor the exports a framework reads by name (a Next page). A namespace import (`import * as ns`) uses every export.
//!
//! shortcut: a name counts as used when any file imports that name from anywhere, so an export
//! imported under the same name from another module is not reported; upgrade by resolving each
//! import to the file it names.
//!
//! shortcut: a CommonJS export assigned as `exports.name = ...` counts as used when any other file
//! names that identifier, since the require that reads it is not resolved; upgrade by resolving the
//! destructured names and member reads of each `require` to the file it loads.

use super::facts::FileFacts;
use super::members::public_files;
use super::over_facts::{FactsCheck, OverFacts};
use super::references::project_entries;
use super::reported;
use crate::domain::dependency::ModuleResolver;
use crate::domain::project::frameworks::is_convention_file;
use crate::domain::project::manifests::{by_directory, nearest};
use crate::domain::project::modules::Symbol;
use std::collections::{BTreeMap, BTreeSet};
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
    pub const fn new(message: String, types: bool) -> OverFacts<Self> {
        OverFacts(Self { message, types })
    }

    /// Whether nothing imports `export` of `file`. A CommonJS export is read through a
    /// destructured require or a member access, so another file naming it counts.
    fn is_unused(&self, export: &Symbol, file: &FileFacts, imported: &BTreeSet<&str>, mentions: &BTreeMap<&str, usize>) -> bool {
        let own = usize::from(file.identifiers.contains_key(&export.name));
        let elsewhere = mentions.get(export.name.as_str()).is_some_and(|count| *count > own);
        is_type(file.modules.kind_of(&export.name)) == self.types
            && !imported.contains(export.name.as_str())
            && !(file.modules.common_js.contains(&export.name) && elsewhere)
            && !(self.types && named_again_in(&file.identifiers, &export.name))
            && !file.public.contains(&export.name)
    }

    fn unused_in(&self, path: &str, file: &FileFacts, imported: &BTreeSet<&str>, mentions: &BTreeMap<&str, usize>) -> Vec<ProjectMatch> {
        file.modules
            .exports
            .iter()
            .filter(|export| self.is_unused(export, file, imported, mentions))
            .map(|export| reported(path, export.span, &self.message, &export.name))
            .collect()
    }
}

impl FactsCheck for UnusedExportCheck {
    fn join_facts(&self, facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let imported: BTreeSet<&str> = facts.values().flat_map(|file| &file.imports).map(|import| import.member.as_str()).collect();
        if imported.contains(NAMESPACE) {
            return Vec::new();
        }
        let resolver = ModuleResolver::of_project(facts.keys().cloned().collect(), files);
        let public = public_files(facts, &resolver, project_entries(facts, files, &resolver));
        let gathered = gathered(facts, &resolver, &imported);
        let manifests = by_directory(files);
        let mut mentions: BTreeMap<&str, usize> = BTreeMap::new();
        for name in facts.values().flat_map(|file| file.identifiers.keys()) {
            *mentions.entry(name).or_insert(0) += 1;
        }
        facts
            .iter()
            .filter(|(path, _)| !public.contains(*path) && !gathered.contains(*path))
            .filter(|(path, _)| !nearest(path, &manifests).is_some_and(|owner| is_convention_file(owner, path)))
            .flat_map(|(path, file)| self.unused_in(path, file, &imported, &mentions))
            .collect()
    }
}

/// The files that an `export * as name` gathers under a name some file imports, and those they
/// pass every export of on: whoever holds the name reads any of their members.
fn gathered(facts: &BTreeMap<String, FileFacts>, resolver: &ModuleResolver, imported: &BTreeSet<&str>) -> BTreeSet<String> {
    let targets = facts
        .iter()
        .flat_map(|(path, file)| file.passed.namespaces.iter().map(move |namespace| (path, namespace)))
        .filter(|(_, (name, _))| imported.contains(name.as_str()))
        .filter_map(|(path, (_, specifier))| resolver.resolve(path, specifier))
        .collect();
    public_files(facts, resolver, targets)
}

/// Whether a type is named again in its own file, past its declaration, as knip counts a type that
/// the file itself refers to as used.
fn named_again_in(names: &BTreeMap<String, usize>, name: &str) -> bool {
    names.get(name).copied().unwrap_or(0) > 1
}

fn is_type(keyword: Option<&str>) -> bool {
    keyword.is_some_and(|keyword| TYPE_KEYWORDS.contains(&keyword))
}
