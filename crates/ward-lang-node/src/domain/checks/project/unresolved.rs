//! Reports a relative or `paths`-alias import, re-export or require that names no file of the
//! project, as knip reports an unresolved import. A file counts when it exists, whatever its language, so an import
//! of a `.vue` file or a stylesheet resolves. A specifier through a hidden folder or build output
//! (`node_modules`, `dist`, ...) is not checked, since those files are not analysed.
//!
//! shortcut: resolves specifiers against the project's files and the module resolver's extension
//! and index rules, without package exports or `baseUrl`-only imports; upgrade by passing the full
//! project layout to the check.

use super::reported;
use crate::domain::project::modules::scan;
use crate::domain::project::paths::ModuleResolver;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const RELATIVE: &str = ".";
const CURRENT_OR_PARENT: [&str; 2] = [".", ".."];
const UNKNOWN_FOLDERS: [&str; 5] = ["node_modules", "target", "build", "dist", "mutants"];

/// The check; `{value}` of the message is the specifier.
#[derive(Debug, Clone)]
pub struct UnresolvedImportCheck {
    message: String,
}

impl UnresolvedImportCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl ProjectCheck for UnresolvedImportCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        self.project_with_files(trees, &ProjectFiles::empty())
    }

    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        let mut known: BTreeSet<String> = trees.keys().cloned().collect();
        known.extend(files.existing_paths().into_iter().map(str::to_owned));
        let resolver = ModuleResolver::of_project(known, files);
        let mut found = Vec::new();
        for (path, tree) in trees {
            for module in scan(tree).specifiers {
                if is_checked(&resolver, path, &module.specifier)
                    && resolver.resolve(path, &module.specifier).is_none()
                {
                    found.push(reported(
                        path,
                        module.span,
                        &self.message,
                        &module.specifier,
                    ));
                }
            }
        }
        found
    }
}

/// A relative specifier, or one that a tsconfig `paths` alias claims, whose every folder is known:
/// not hidden, and not build output.
fn is_checked(resolver: &ModuleResolver, path: &str, specifier: &str) -> bool {
    (specifier.starts_with(RELATIVE) || resolver.declares_alias(path, specifier))
        && !specifier.split('/').any(is_unknown)
}

fn is_unknown(segment: &str) -> bool {
    UNKNOWN_FOLDERS.contains(&segment)
        || (segment.starts_with('.') && !CURRENT_OR_PARENT.contains(&segment))
}
