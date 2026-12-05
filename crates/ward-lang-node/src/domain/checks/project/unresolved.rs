//! Reports a relative import that names no file of the project, as knip reports unresolved imports.
//! A specifier through a hidden folder or build output (`node_modules`, `dist`, ...) is not checked,
//! since those files are not analysed.

use super::reported;
use crate::domain::project::modules::scan;
use crate::domain::project::paths::ModuleResolver;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;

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
        let resolver = ModuleResolver::new(trees.keys().cloned().collect());
        let mut found = Vec::new();
        for (path, tree) in trees {
            for module in scan(tree).specifiers {
                if is_checked(&module.specifier)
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

/// A relative specifier whose every folder is known: not hidden, and not build output.
fn is_checked(specifier: &str) -> bool {
    specifier.starts_with(RELATIVE) && !specifier.split('/').any(is_unknown)
}

fn is_unknown(segment: &str) -> bool {
    UNKNOWN_FOLDERS.contains(&segment)
        || (segment.starts_with('.') && !CURRENT_OR_PARENT.contains(&segment))
}
