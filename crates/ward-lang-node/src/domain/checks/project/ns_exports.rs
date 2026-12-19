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

use super::members::public_files;
use super::reported;
use super::symbols::Project;
use crate::domain::project::entries::entry_paths;
use crate::domain::project::imports::{ImportedName, imported_names};
use crate::domain::project::members::member_usage;
use crate::domain::project::modules::{STAR_EXPORT, scan};
use crate::domain::project::identifier_counts;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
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
    pub const fn new(message: String, types: bool) -> Self {
        Self { message, types }
    }

    /// The members the project reads from `target`, or none when it reads it in a way that names no
    /// member or never through a namespace import.
    fn members_read(project: &Project<'_>, target: &str) -> Option<BTreeSet<String>> {
        let mut members = BTreeSet::new();
        let mut namespaced = false;
        for (from, tree) in project.trees.iter().filter(|(from, _)| *from != target) {
            let writes = scan(tree).specifiers.iter().filter(|s| project.target(from, &s.specifier) == Some(target)).count();
            let imports: Vec<ImportedName> =
                imported_names(tree).into_iter().filter(|i| project.target(from, &i.specifier) == Some(target)).collect();
            if writes != imports.len() {
                return None;
            }
            for import in imports {
                if import.member == NAMESPACE {
                    let usage = member_usage(tree, &import.local);
                    if usage.escaped {
                        return None;
                    }
                    namespaced = true;
                    members.extend(usage.members);
                } else {
                    members.insert(import.member);
                }
            }
        }
        namespaced.then_some(members)
    }

    fn unused_in(&self, path: &str, project: &Project<'_>) -> Vec<ProjectMatch> {
        let Some(read) = Self::members_read(project, path) else { return Vec::new() };
        let tree = &project.trees[path];
        let facts = scan(tree);
        let names = identifier_counts(tree);
        facts
            .exports
            .iter()
            .filter(|export| export.name != DEFAULT && !export.name.starts_with(STAR_EXPORT))
            .filter(|export| is_type(facts.kind_of(&export.name)) == self.types)
            .filter(|export| !read.contains(&export.name) && !facts.common_js.contains(&export.name))
            .filter(|export| !(self.types && names.get(&export.name).copied().unwrap_or(0) > 1))
            .map(|export| reported(path, export.span, &self.message, &export.name))
            .collect()
    }
}

impl ProjectCheck for NamespaceExportCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        self.project_with_files(trees, &ProjectFiles::empty())
    }

    fn project_with_files(&self, trees: &BTreeMap<String, SyntaxNode>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let project = Project::new(trees, files);
        let paths: BTreeSet<String> = trees.keys().cloned().collect();
        let public = public_files(trees, &crate::domain::dependency::ModuleResolver::of_project(paths.clone(), files), entry_paths(files, &paths));
        trees.keys().filter(|path| !public.contains(*path)).flat_map(|path| self.unused_in(path, &project)).collect()
    }
}

fn is_type(keyword: Option<&str>) -> bool {
    keyword.is_some_and(|keyword| TYPE_KEYWORDS.contains(&keyword))
}
