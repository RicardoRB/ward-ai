//! Reports an export that the project reaches only through namespace imports that never name it, as
//! knip reports exports and exported types "in a used namespace": `import * as ns from "./m"` with
//! `ns.a` read and `b` exported by `./m` but named nowhere. The unused-export check stays silent for
//! such a file, since a namespace import uses every export; this check is the one that looks inside.
//!
//! A file is skipped, with no report, when the project uses it in a way that names no member: a
//! namespace that escapes (passed as a value, indexed, spread), a `require`, a dynamic import, a
//! re-export or a side-effect import of it, or when it is an entry file or reached by a star
//! re-export of one.
//!
//! shortcut: a type counts as used when its own file names it again; the export of `default` is not
//! reported; upgrade by resolving each member read to the declaration it reaches.

use super::facts::FileFacts;
use super::over_facts::{FactsCheck, OverFacts};
use super::members::public_files;
use super::reported;
use super::symbols::Project;
use super::references::project_entries;
use crate::domain::project::imports::ImportedName;
use crate::domain::project::modules::STAR_EXPORT;
use crate::domain::dependency::ModuleResolver;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const NAMESPACE: &str = "*";
const DEFAULT: &str = "default";
const TYPE_KEYWORDS: [&str; 2] = ["type", "interface"];

/// The check of the exported values, or of the exported types; `{value}` of the message is the
/// export name.
#[derive(Debug, Clone)]
pub struct NamespaceExportCheck {
    message: String,
    types: bool,
}

impl NamespaceExportCheck {
    /// The check with its message; `types` reports exported types instead of values.
    #[must_use]
    pub const fn new(message: String, types: bool) -> OverFacts<Self> {
        OverFacts(Self { message, types })
    }

    /// The members the project reads from `target`, or none when it reads it in a way that names no
    /// member or never through a namespace import. `readers` holds what each file that names
    /// `target` writes of it.
    fn members_read(project: &Project<'_>, target: &str, readers: &Readers<'_>) -> Option<BTreeSet<String>> {
        let mut members = BTreeSet::new();
        let mut namespaced = false;
        for (from, read) in readers.get(target).into_iter().flatten().filter(|(from, _)| **from != target) {
            if read.writes != read.imports.len() {
                return None;
            }
            let file = &project.files[*from];
            for import in &read.imports {
                if import.member == NAMESPACE {
                    namespaced = true;
                    if let Some(usage) = file.usage.get(&import.local) {
                        if usage.escaped {
                            return None;
                        }
                        members.extend(usage.members.iter().cloned());
                    }
                } else {
                    members.insert(import.member.clone());
                }
            }
        }
        namespaced.then_some(members)
    }

    fn unused_in(&self, path: &str, project: &Project<'_>, readers: &Readers<'_>) -> Vec<ProjectMatch> {
        let Some(read) = Self::members_read(project, path, readers) else { return Vec::new() };
        let file = &project.files[path];
        let facts = &file.modules;
        facts
            .exports
            .iter()
            .filter(|export| export.name != DEFAULT && !export.name.starts_with(STAR_EXPORT))
            .filter(|export| is_type(facts.kind_of(&export.name)) == self.types)
            .filter(|export| !read.contains(&export.name) && !facts.common_js.contains(&export.name))
            .filter(|export| !file.public.contains(&export.name))
            .filter(|export| !(self.types && file.identifiers.get(&export.name).copied().unwrap_or(0) > 1))
            .map(|export| reported(path, export.span, &self.message, &export.name))
            .collect()
    }
}

impl FactsCheck for NamespaceExportCheck {
    fn join_facts(&self, facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let project = Project::new(facts, files);
        let resolver = ModuleResolver::of_project(facts.keys().cloned().collect(), files);
        let public = public_files(facts, &resolver, project_entries(facts, files, &resolver));
        let readers = readers_of(&project);
        facts.keys().filter(|path| !public.contains(*path)).flat_map(|path| self.unused_in(path, &project, &readers)).collect()
    }
}

/// What one file writes of another: how many specifiers resolve to it and the named imports that do.
#[derive(Default)]
struct Written {
    writes: usize,
    imports: Vec<ImportedName>,
}

/// For each project file, the files that write something that resolves to it, each with what it writes.
type Readers<'t> = BTreeMap<&'t str, BTreeMap<&'t str, Written>>;

/// The readers of every file, found once for the project: each specifier and import is resolved
/// once, not once for each file that it might read.
fn readers_of<'t>(project: &Project<'t>) -> Readers<'t> {
    let mut readers: Readers<'t> = BTreeMap::new();
    for (from, file) in project.files {
        for specifier in &file.modules.specifiers {
            if let Some(target) = project.target(from, &specifier.specifier) {
                readers.entry(target).or_default().entry(from.as_str()).or_default().writes += 1;
            }
        }
        for import in &file.imports {
            if let Some(target) = project.target(from, &import.specifier) {
                readers.entry(target).or_default().entry(from.as_str()).or_default().imports.push(import.clone());
            }
        }
    }
    readers
}

fn is_type(keyword: Option<&str>) -> bool {
    keyword.is_some_and(|keyword| TYPE_KEYWORDS.contains(&keyword))
}
