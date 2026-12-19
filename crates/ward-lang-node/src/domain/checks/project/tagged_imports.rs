//! Reports a named import of a project file whose declaration a JSDoc tag marks: `@deprecated`
//! (the declaration is retired), or `@private` and `@package` (the declaration limits who may
//! import it), as the language servers read those tags.
//!
//! The visibility of an export is `public` unless its JSDoc says otherwise. A `package` export may
//! be imported from the folder of its file and the folders below it. A `private` export may not be
//! imported from another file, except that a private export of an index file (`index` or `mod`) may be
//! imported from the folder of that file and the folders below it.
//!
//! shortcut: reads only named imports of the declaration's own file; a re-export chain, a default
//! import, a namespace import, `require` and dynamic imports are not followed; upgrade by following
//! each export to the declaration it re-exports.

use super::reported;
use super::symbols::Project;
use crate::domain::project::jsdoc::{Tags, declaration_tags};
use crate::domain::project::paths::parent;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const INDEX_FILES: [&str; 2] = ["index", "mod"];

/// Which tag the check reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportTag {
    /// `@deprecated`.
    Deprecated,
    /// `@private`, `@package` and `@access`.
    Visibility,
}

/// The check; `{value}` of the message is the imported name and `{visibility}` the visibility tag.
#[derive(Debug, Clone)]
pub struct TaggedImportCheck {
    message: String,
    tag: ImportTag,
}

impl TaggedImportCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String, tag: ImportTag) -> Self {
        Self { message, tag }
    }

    /// The visibility word to report for an import of a declaration tagged `tags` from `from`.
    fn breach(&self, tags: &Tags, from: &str, target: &str) -> Option<String> {
        match self.tag {
            ImportTag::Deprecated => tags.has("deprecated").then(String::new),
            ImportTag::Visibility => {
                let visibility = tags.visibility()?;
                (!may_import(visibility, from, target)).then(|| visibility.to_owned())
            }
        }
    }
}

impl ProjectCheck for TaggedImportCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        self.project_with_files(trees, &ProjectFiles::empty())
    }

    fn project_with_files(&self, trees: &BTreeMap<String, SyntaxNode>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let project = Project::new(trees, files);
        let mut tags: BTreeMap<&str, BTreeMap<String, Tags>> = BTreeMap::new();
        let mut found = Vec::new();
        for from in trees.keys() {
            for import in project.named_imports(from) {
                let declared = tags.entry(import.target).or_insert_with(|| {
                    let read = declaration_tags(&trees[import.target]);
                    log::debug!("event=jsdoc_tags_read file={} declarations={}", import.target, read.len());
                    read
                });
                if let Some(visibility) = declared.get(&import.name.member).and_then(|t| self.breach(t, from, import.target)) {
                    log::debug!("event=tagged_import_reported file={from} name={} tag={:?}", import.name.member, self.tag);
                    let message = self.message.replace("{visibility}", &visibility);
                    found.push(reported(from, import.name.span, &message, &import.name.member));
                }
            }
        }
        found
    }
}

/// Whether the file `from` may import an export of `target` whose visibility is `visibility`.
fn may_import(visibility: &str, from: &str, target: &str) -> bool {
    let folder = parent(target);
    let inside = folder.is_empty() || from.starts_with(&format!("{folder}/"));
    match visibility {
        "package" => inside,
        "private" => inside && is_index(target),
        _ => true,
    }
}

fn is_index(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.split('.').next().unwrap_or(name);
    INDEX_FILES.contains(&stem)
}
