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

use super::facts::FileFacts;
use super::over_facts::{FactsCheck, OverFacts};
use super::reported;
use super::symbols::Project;
use std::collections::{BTreeMap, BTreeSet};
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
    pub const fn new(message: String, tag: String) -> OverFacts<Self> {
        OverFacts(Self { message, tag })
    }

    /// The names that `file` declares with the tag.
    fn tagged_in<'f>(&self, file: &'f FileFacts) -> BTreeSet<&'f str> {
        file.tags.iter().filter(|(_, tags)| tags.has(&self.tag)).map(|(name, _)| name.as_str()).collect()
    }

    /// The names of `path` that a use of reports: the local ones, each with whether an import binds
    /// it, and the tagged members of each namespace import.
    fn marked<'t>(&self, path: &str, project: &Project<'t>) -> (BTreeMap<&'t str, bool>, BTreeMap<&'t str, BTreeSet<&'t str>>) {
        let file = &project.files[path];
        let mut local: BTreeMap<&str, bool> = self.tagged_in(file).into_iter().map(|name| (name, false)).collect();
        let mut namespaces: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for import in &file.imports {
            let Some(target) = project.target(path, &import.specifier).filter(|target| *target != path) else { continue };
            let names = self.tagged_in(&project.files[target]);
            if import.member == NAMESPACE {
                namespaces.insert(&import.local, names);
            } else if import.member != DEFAULT && names.contains(import.member.as_str()) {
                local.insert(&import.local, true);
            }
        }
        (local, namespaces)
    }

    fn uses_in(&self, path: &str, project: &Project<'_>) -> Vec<ProjectMatch> {
        let (local, namespaces) = self.marked(path, project);
        if local.is_empty() && namespaces.is_empty() {
            return Vec::new();
        }
        // by the place of each reference, the order of the source
        let mut found = BTreeMap::new();
        for (name, uses) in &project.files[path].uses {
            let bound_once = |imported: bool| uses.others == usize::from(!imported);
            if let Some(imported) = local.get(name.as_str())
                && bound_once(*imported)
            {
                for reference in &uses.references {
                    found.insert(reference.span.start_offset(), reported(path, reference.span, &self.message, name));
                }
            } else if let Some(members) = namespaces.get(name.as_str())
                && bound_once(true)
            {
                let tagged = uses.references.iter().filter_map(|reference| Some((reference, reference.member.as_ref()?)));
                for (reference, member) in tagged.filter(|(_, member)| members.contains(member.name.as_str())) {
                    found.insert(reference.span.start_offset(), reported(path, member.span, &self.message, &member.name));
                }
            }
        }
        found.into_values().collect()
    }
}

impl FactsCheck for TaggedUseCheck {
    fn join_facts(&self, facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let project = Project::new(facts, files);
        facts.keys().flat_map(|path| self.uses_in(path, &project)).collect()
    }
}
