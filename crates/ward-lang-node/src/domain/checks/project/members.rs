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

use super::reported;
use crate::domain::project::imports::{ImportedName, imported_names};
use crate::domain::project::members::{MemberUsage, declared_members, member_usage};
use crate::domain::project::entries::entry_paths;
use crate::domain::project::modules::{STAR_EXPORT, scan};
use crate::domain::dependency::ModuleResolver;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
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
    pub const fn new(message: String, keyword: String) -> Self {
        Self { message, keyword }
    }

    /// The names `tree` exports as a declaration of the checked keyword.
    fn declared_names(&self, tree: &SyntaxNode) -> Vec<String> {
        scan(tree)
            .kinds
            .into_iter()
            .filter(|(_, kind)| *kind == self.keyword)
            .map(|(name, _)| name)
            .collect()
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
        declared_members(&project.trees[path], name, &self.keyword)
            .into_iter()
            .filter(|member| !usage.members.contains(&member.name))
            .map(|member| reported(path, member.span, &self.message, &member.name))
            .collect()
    }
}

impl ProjectCheck for UnusedMemberCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        self.project_with_files(trees, &ProjectFiles::empty())
    }

    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        let paths: BTreeSet<String> = trees.keys().cloned().collect();
        let resolver = ModuleResolver::of_project(paths.clone(), files);
        let public = public_files(trees, &resolver, entry_paths(files, &paths));
        let importers = importers_of(trees, &resolver);
        let project = Project { trees, public, importers };
        trees
            .iter()
            .flat_map(|(path, tree)| {
                self.declared_names(tree)
                    .into_iter()
                    .flat_map(|name| self.unused_members(path, &name, &project))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

/// The files of the project and the resolver of their relative and tsconfig imports.
struct Project<'t> {
    trees: &'t BTreeMap<String, SyntaxNode>,
    /// The entry files and the files they reach through `export * from`: their exports are public.
    public: BTreeSet<String>,
    /// For each file, the imports of the other files that resolve to it, with the file that writes
    /// each, in path order.
    importers: Importers<'t>,
}

type Importers<'t> = BTreeMap<String, Vec<(&'t SyntaxNode, ImportedName)>>;

/// The importers of every file, found once for the project.
fn importers_of<'t>(trees: &'t BTreeMap<String, SyntaxNode>, resolver: &ModuleResolver) -> Importers<'t> {
    let mut importers: Importers<'t> = BTreeMap::new();
    for (from, tree) in trees {
        for imported in imported_names(tree) {
            if let Some(target) = resolver.resolve(from, &imported.specifier).filter(|target| target != from) {
                importers.entry(target).or_default().push((tree, imported));
            }
        }
    }
    importers
}

/// The `entries` and every file that a chain of star re-exports from them reaches.
pub(super) fn public_files(
    trees: &BTreeMap<String, SyntaxNode>,
    resolver: &ModuleResolver,
    entries: BTreeSet<String>,
) -> BTreeSet<String> {
    let mut public = BTreeSet::new();
    let mut queue: VecDeque<String> = entries.into_iter().collect();
    while let Some(path) = queue.pop_front() {
        let Some(tree) = trees.get(&path) else { continue };
        if !public.insert(path.clone()) {
            continue;
        }
        for export in scan(tree).exports {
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
        let mut usage = member_usage(&self.trees[path], name);
        for (tree, imported) in self.importers.get(path).into_iter().flatten() {
            if let Some(reached) = reached_by(tree, imported, name) {
                usage.absorb(reached);
            }
        }
        usage
    }
}

/// The use an import makes of the declaring module's `name`, or none when it names another.
fn reached_by(tree: &SyntaxNode, imported: &ImportedName, name: &str) -> Option<MemberUsage> {
    if imported.member == NAMESPACE_IMPORT {
        return Some(MemberUsage {
            escaped: true,
            ..MemberUsage::default()
        });
    }
    (imported.member == name).then(|| member_usage(tree, &imported.local))
}
