//! Reports a use of a declaration that a JSDoc tag marks (`@deprecated`, `@experimental`,
//! `@developerPreview`), as typescript-eslint reports a reference to deprecated code. The marked
//! declarations are the top-level ones of the same file and the named exports of project files that
//! the file imports by name (or reaches as `namespace.member`).
//!
//! A name is read only when the file binds it exactly once (its declaration, or its import), so a
//! parameter or a local that shadows it keeps the check silent; a property key and a property after a
//! dot are not uses; an import or export list entry is not a use.
//!
//! shortcut: members of classes and interfaces, overloads, default imports, re-exports and the
//! declarations of packages (their `.d.ts` files are not project files) are not followed; upgrade
//! with the declaration files of the dependencies and resolved member types.

use super::reported;
use super::symbols::Project;
use crate::domain::project::occurrences::{Occurrence, Role, occurrences, other_counts};
use crate::domain::project::imports::imported_names;
use crate::domain::project::jsdoc::declaration_tags;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const NAMESPACE: &str = "*";
const DEFAULT: &str = "default";

/// The check of one tag; `{value}` of the message is the name.
#[derive(Debug, Clone)]
pub struct TaggedUseCheck {
    message: String,
    tag: String,
}

impl TaggedUseCheck {
    /// The check of `tag` (without the `@`) with its message.
    #[must_use]
    pub const fn new(message: String, tag: String) -> Self {
        Self { message, tag }
    }

    /// The names of `path` that carry the tag.
    fn tagged_in(&self, tree: &SyntaxNode) -> BTreeSet<String> {
        let names: BTreeSet<String> = declaration_tags(tree)
            .into_iter()
            .filter(|(_, tags)| tags.has(&self.tag))
            .map(|(name, _)| name)
            .collect();
        log::debug!("event=tagged_declarations_read tag={} count={}", self.tag, names.len());
        names
    }

    fn uses_in(&self, path: &str, project: &Project<'_>, tagged: &mut BTreeMap<String, BTreeSet<String>>) -> Vec<ProjectMatch> {
        let tree = &project.trees[path];
        let own = tagged.entry(path.to_owned()).or_insert_with(|| self.tagged_in(tree)).clone();
        let mut local: BTreeMap<String, bool> = own.into_iter().map(|name| (name, false)).collect();
        let mut namespaces: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for import in imported_names(tree) {
            let Some(target) = project.target(path, &import.specifier).filter(|target| *target != path) else { continue };
            let names = tagged.entry(target.to_owned()).or_insert_with(|| self.tagged_in(&project.trees[target])).clone();
            if import.member == NAMESPACE {
                namespaces.insert(import.local, names);
            } else if import.member != DEFAULT && names.contains(&import.member) {
                local.insert(import.local, true);
            }
        }
        if local.is_empty() && namespaces.is_empty() {
            return Vec::new();
        }
        let seen = occurrences(tree);
        let others = other_counts(&seen);
        let bound_once = |name: &str, imported: bool| others.get(name).copied().unwrap_or(0) == usize::from(!imported);
        let mut found = Vec::new();
        for (index, occurrence) in seen.iter().enumerate() {
            if occurrence.role != Role::Reference || occurrence.after_dot {
                continue;
            }
            if let Some(imported) = local.get(&occurrence.name)
                && bound_once(&occurrence.name, *imported)
            {
                found.push(reported(path, occurrence.span, &self.message, &occurrence.name));
            } else if let Some(members) = namespaces.get(&occurrence.name)
                && bound_once(&occurrence.name, true)
                && let Some(member) = member_after(&seen, index)
                && members.contains(&member.name)
            {
                found.push(reported(path, member.span, &self.message, &member.name));
            }
        }
        found
    }
}

/// The identifier written as `name.member` after the occurrence at `index`.
fn member_after(seen: &[Occurrence], index: usize) -> Option<&Occurrence> {
    let member = seen.get(index + 1)?;
    (member.after_dot && member.previous.as_deref() == Some(".") && seen[index].next.as_deref() == Some(".")).then_some(member)
}

impl ProjectCheck for TaggedUseCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        self.project_with_files(trees, &ProjectFiles::empty())
    }

    fn project_with_files(&self, trees: &BTreeMap<String, SyntaxNode>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let project = Project::new(trees, files);
        let mut tagged = BTreeMap::new();
        trees.keys().flat_map(|path| self.uses_in(path, &project, &mut tagged)).collect()
    }
}
