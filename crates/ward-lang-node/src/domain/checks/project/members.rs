//! Reports a member of an exported enum or namespace that no file of the project reaches as
//! `name.member`, as knip reports unused enum and namespace members. A name that a file uses in any
//! other way (passed as a value, indexed, spread, re-exported, or namespace-imported) uses every
//! member of it, so nothing is reported for that object. A namespace that an entry file exports,
//! directly or through a chain of `export * from`, is public API, and so are its members. The members
//! of a namespace named `JSX` are not reported either: the TypeScript compiler looks that namespace
//! up by name, and a package that ships it offers its members to every consumer.
//!
//! shortcut: follows named imports that resolve to the declaring file, and `export * from` chains
//! of entry files, not named re-exports (`export { a } from`); upgrade by following those too.

use super::facts::FileFacts;
use super::over_facts::{FactsCheck, OverFacts};
use super::reported;
use crate::domain::project::imports::ImportedName;
use crate::domain::project::members::MemberUsage;
use crate::domain::project::entries::entry_paths;
use crate::domain::project::modules::STAR_EXPORT;
use crate::domain::dependency::ModuleResolver;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const NAMESPACE_IMPORT: &str = "*";
const NAMESPACE: &str = "namespace";
const JSX_NAMESPACE: &str = "JSX";

/// The check of the members of exported enums, or of exported namespaces; `{value}` of the message
/// is the member name.
#[derive(Debug, Clone)]
pub struct UnusedMemberCheck {
    message: String,
    keyword: String,
}

impl UnusedMemberCheck {
    /// The check with its message; `keyword` is the declaration to check, `enum` or `namespace`.
    #[must_use]
    pub const fn new(message: String, keyword: String) -> OverFacts<Self> {
        OverFacts(Self { message, keyword })
    }

    /// The names `file` exports as a declaration of the checked keyword.
    fn declared_names<'f>(&self, file: &'f FileFacts) -> impl Iterator<Item = &'f str> {
        file.modules.kinds.iter().filter(|(_, kind)| *kind == self.keyword).map(|(name, _)| name.as_str())
    }

    /// Whether `name`, declared in `path`, is a namespace whose members are public: the one the
    /// TypeScript compiler reads for JSX typing, or one that an entry file exports.
    fn is_public_namespace(&self, path: &str, name: &str, project: &Project<'_>) -> bool {
        self.keyword == NAMESPACE && (name == JSX_NAMESPACE || project.public.contains(path))
    }

    /// The members of `name` in `path` that nothing in the project reaches.
    fn unused_members(&self, path: &str, name: &str, project: &Project<'_>) -> Vec<ProjectMatch> {
        let usage = project.usage(path, name);
        if usage.escaped || self.is_public_namespace(path, name, project) {
            return Vec::new();
        }
        project.files[path]
            .members
            .get(name)
            .into_iter()
            .flatten()
            .filter(|member| !usage.members.contains(&member.name))
            .map(|member| reported(path, member.span, &self.message, &member.name))
            .collect()
    }
}

impl FactsCheck for UnusedMemberCheck {
    fn join_facts(&self, facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let paths: BTreeSet<String> = facts.keys().cloned().collect();
        let resolver = ModuleResolver::of_project(paths.clone(), files);
        let public = public_files(facts, &resolver, entry_paths(files, &paths));
        let importers = importers_of(facts, &resolver);
        let project = Project { files: facts, public, importers };
        facts
            .iter()
            .flat_map(|(path, file)| {
                self.declared_names(file)
                    .flat_map(|name| self.unused_members(path, name, &project))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

/// The files of the project and what reaches each.
struct Project<'t> {
    files: &'t BTreeMap<String, FileFacts>,
    /// The entry files and the files they reach through `export * from`: their exports are public.
    public: BTreeSet<String>,
    /// For each file, the imports of the other files that resolve to it, with the file that writes
    /// each, in path order.
    importers: Importers<'t>,
}

type Importers<'t> = BTreeMap<String, Vec<(&'t FileFacts, &'t ImportedName)>>;

/// The importers of every file, found once for the project.
fn importers_of<'t>(facts: &'t BTreeMap<String, FileFacts>, resolver: &ModuleResolver) -> Importers<'t> {
    let mut importers: Importers<'t> = BTreeMap::new();
    for (from, file) in facts {
        for imported in &file.imports {
            if let Some(target) = resolver.resolve(from, &imported.specifier).filter(|target| target != from) {
                importers.entry(target).or_default().push((file, imported));
            }
        }
    }
    importers
}

/// The `entries` and every file that a chain of star re-exports from them reaches.
pub(super) fn public_files(
    facts: &BTreeMap<String, FileFacts>,
    resolver: &ModuleResolver,
    entries: BTreeSet<String>,
) -> BTreeSet<String> {
    let mut public = BTreeSet::new();
    let mut queue: VecDeque<String> = entries.into_iter().collect();
    while let Some(path) = queue.pop_front() {
        let Some(file) = facts.get(&path) else { continue };
        if !public.insert(path.clone()) {
            continue;
        }
        for export in &file.modules.exports {
            if let Some(source) = export.name.strip_prefix(STAR_EXPORT) {
                queue.extend(resolver.resolve(&path, source));
            }
        }
    }
    public
}

impl Project<'_> {
    /// The combined use of `name`, declared in `path`, by the file and by its importers.
    fn usage(&self, path: &str, name: &str) -> MemberUsage {
        let mut usage = self.files[path].usage.get(name).cloned().unwrap_or_default();
        for (file, imported) in self.importers.get(path).into_iter().flatten() {
            if let Some(reached) = reached_by(file, imported, name) {
                usage.absorb(reached);
            }
        }
        usage
    }
}

/// The use an import makes of the declaring module's `name`, or none when it names another.
fn reached_by(file: &FileFacts, imported: &ImportedName, name: &str) -> Option<MemberUsage> {
    if imported.member == NAMESPACE_IMPORT {
        return Some(MemberUsage {
            escaped: true,
            ..MemberUsage::default()
        });
    }
    (imported.member == name).then(|| file.usage.get(&imported.local).cloned().unwrap_or_default())
}
