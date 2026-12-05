//! Reports a member of an exported enum or namespace that no file of the project reaches as
//! `name.member`, as knip reports unused enum and namespace members. A name that a file uses in any
//! other way (passed as a value, indexed, spread, re-exported, or namespace-imported) uses every
//! member of it, so nothing is reported for that object.
//!
//! shortcut: follows named imports that resolve to the declaring file, not re-exports through a
//! barrel; upgrade by following export-from chains.

use super::reported;
use crate::domain::project::imports::{ImportedName, imported_names};
use crate::domain::project::members::{MemberUsage, declared_members, member_usage};
use crate::domain::project::modules::scan;
use crate::domain::project::paths::ModuleResolver;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const NAMESPACE_IMPORT: &str = "*";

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

    /// The members of `name` in `path` that nothing in the project reaches.
    fn unused_members(&self, path: &str, name: &str, project: &Project<'_>) -> Vec<ProjectMatch> {
        let usage = project.usage(path, name);
        if usage.escaped {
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
        let project = Project {
            trees,
            resolver: ModuleResolver::of_project(trees.keys().cloned().collect(), files),
        };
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
    resolver: ModuleResolver,
}

impl Project<'_> {
    /// The combined use of `name`, declared in `path`, by the file and by its importers.
    fn usage(&self, path: &str, name: &str) -> MemberUsage {
        let mut usage = member_usage(&self.trees[path], name);
        for (from, tree) in self.trees.iter().filter(|(from, _)| *from != path) {
            for imported in imported_names(tree) {
                if self.resolver.resolve(from, &imported.specifier).as_deref() == Some(path)
                    && let Some(reached) = reached_by(tree, &imported, name)
                {
                    usage.absorb(reached);
                }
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
