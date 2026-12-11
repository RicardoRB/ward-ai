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
}

impl FrameworkNodeCheck {
    /// The check of `inner`, for the packages that declare `framework`.
    #[must_use]
    pub fn new(framework: String, inner: Box<dyn RuleCheck>) -> Self {
        Self { framework, inner }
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
            .filter(|(path, _)| is_declared(path, &declaring))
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
