//! A node rule that gives advice of one framework, such as using its image component instead of
//! `<img>`. The advice holds only where the framework exists, so the rule reports a file only when
//! the `package.json` of its package, or of a directory above it, declares the framework.

use crate::domain::project::manifests::{SECTIONS, by_directory, directory_of, names};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{ProjectCheck, RuleCheck};
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

/// The check that runs `inner` over the files of the packages that declare `framework`.
pub struct FrameworkNodeCheck {
    framework: String,
    inner: Box<dyn RuleCheck>,
    skip_root_layout: bool,
}

impl FrameworkNodeCheck {
    /// The check of `inner`, for the packages that declare `framework`. With `skip_root_layout`
    /// it leaves out the root layout of the Next app router (`app/layout.tsx`): that router has
    /// no `next/head`, so a `<head>` there is the way to add what the Metadata API does not cover.
    #[must_use]
    pub fn new(framework: String, inner: Box<dyn RuleCheck>, skip_root_layout: bool) -> Self {
        Self { framework, inner, skip_root_layout }
    }

    fn is_skipped(&self, path: &str) -> bool {
        self.skip_root_layout && is_app_root_layout(path)
    }
}

/// Whether a directory in `declaring`, `path`'s own or one above it, holds `path`.
fn is_declared(path: &str, declaring: &BTreeSet<String>) -> bool {
    let mut directory = directory_of(path);
    loop {
        if declaring.contains(directory) {
            return true;
        }
        if directory.is_empty() {
            return false;
        }
        directory = directory_of(directory);
    }
}

/// Whether `path` is `layout.<ts|tsx|js|jsx>` directly inside a folder named `app`.
fn is_app_root_layout(path: &str) -> bool {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let in_app = folder == "app" || folder.ends_with("/app");
    in_app && ["layout.tsx", "layout.ts", "layout.jsx", "layout.js"].contains(&name)
}

impl ProjectCheck for FrameworkNodeCheck {
    fn project(&self, _trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        Vec::new()
    }

    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        let declaring: BTreeSet<String> = by_directory(files)
            .into_values()
            .filter(|owner| names(&owner.manifest, &SECTIONS).contains(&self.framework))
            .map(|owner| owner.directory)
            .collect();
        trees
            .iter()
            .filter(|(path, _)| is_declared(path, &declaring) && !self.is_skipped(path))
            .filter_map(|(path, tree)| {
                SourceUnit::new(path.clone(), AnalysisLanguage::TypeScript, "")
                    .ok()
                    .map(|unit| (path, self.inner.matches(tree, &unit)))
            })
            .flat_map(|(path, found)| {
                found.into_iter().map(|m| ProjectMatch {
                    path: path.clone(),
                    span: m.span,
                    message: m.message,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::is_app_root_layout;

    #[test]
    fn only_a_layout_file_directly_in_an_app_folder_is_the_root_layout() {
        assert!(is_app_root_layout("app/layout.tsx"));
        assert!(is_app_root_layout("web/src/app/layout.js"));
        assert!(!is_app_root_layout("app/page.tsx"));
        assert!(!is_app_root_layout("app/blog/layout.tsx"));
        assert!(!is_app_root_layout("webapp/layout.tsx"));
    }
}
