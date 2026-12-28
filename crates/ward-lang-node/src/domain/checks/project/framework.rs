//! A node rule that gives advice of one framework, such as using its image component instead of
//! `<img>`. The advice holds only where the framework exists, so the rule reports a file only when
//! the `package.json` of its package, or of a directory above it, declares the framework. Advice
//! that needs a version of the framework holds only where the nearest of those manifests declares
//! that version or a later one.

use super::facts::{decode, encode};
use crate::domain::project::manifest::{NodeManifest, Value};
use crate::domain::project::manifests::{SECTIONS, by_directory, directory_of, names};
use crate::domain::project::version_range::{self, Version};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{FileSummaries, ProjectCheck, RuleCheck};
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

/// The check that runs `inner` over the files of the packages that declare `framework`.
pub struct FrameworkNodeCheck {
    framework: String,
    inner: Box<dyn RuleCheck>,
    skip_root_layout: bool,
    reads_path: bool,
    version: Option<Version>,
}

/// What `inner` finds in one file: the place and message of each match.
type Found = Vec<(Option<Span>, String)>;

/// The file name under which a file is summarized: an `inner` that does not select files by their
/// path finds the same under any.
const ANY_PATH: &str = "summary.ts";

impl FrameworkNodeCheck {
    /// The check of `inner`, for the packages that declare `framework`. With `skip_root_layout`
    /// it leaves out the root layout of the Next app router (`app/layout.tsx`): that router has
    /// no `next/head`, so a `<head>` there is the way to add what the Metadata API does not cover.
    #[must_use]
    pub fn new(framework: String, inner: Box<dyn RuleCheck>, skip_root_layout: bool) -> Self {
        Self { framework, inner, skip_root_layout, reads_path: false, version: None }
    }

    /// The check whose `inner` selects files by their path, which therefore reads every tree.
    #[must_use]
    pub fn reading_paths(mut self, reads_path: bool) -> Self {
        self.reads_path = reads_path;
        self
    }

    /// The check whose advice needs `version` of the framework or a later one.
    #[must_use]
    pub const fn needing(mut self, version: Option<Version>) -> Self {
        self.version = version;
        self
    }

    fn is_skipped(&self, path: &str) -> bool {
        self.skip_root_layout && is_app_root_layout(path)
    }

    fn found(&self, path: &str, tree: &SyntaxNode) -> Found {
        SourceUnit::new(path, AnalysisLanguage::TypeScript, "")
            .map(|unit| self.inner.matches(tree, &unit).into_iter().map(|m| (m.span, m.message)).collect())
            .unwrap_or_default()
    }

    /// The matches of the files, of those under a manifest that declares the framework.
    fn report(&self, found: impl IntoIterator<Item = (String, Found)>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let declaring: BTreeMap<String, bool> = by_directory(files)
            .into_values()
            .filter(|owner| names(&owner.manifest, &SECTIONS).contains(&self.framework))
            .map(|owner| (owner.directory, self.is_new_enough(&owner.manifest)))
            .collect();
        found
            .into_iter()
            .filter(|(path, _)| is_declared(path, &declaring) && !self.is_skipped(path))
            .flat_map(|(path, found)| found.into_iter().map(move |(span, message)| ProjectMatch { path: path.clone(), span, message }))
            .collect()
    }
}

impl FrameworkNodeCheck {
    /// Whether the version that `manifest` declares, in the first section that names the
    /// framework, is the needed one or a later one.
    fn is_new_enough(&self, manifest: &NodeManifest) -> bool {
        let Some(needed) = self.version else { return true };
        let declared = SECTIONS.iter().find_map(|section| manifest.entries(section).iter().find(|entry| entry.key == self.framework));
        let Some(Value::Text(range)) = declared.map(|entry| &entry.value) else { return false };
        version_range::lowest(range).is_some_and(|lowest| lowest >= needed)
    }
}

/// Whether the nearest directory of `declaring`, `path`'s own or one above it, allows the advice.
fn is_declared(path: &str, declaring: &BTreeMap<String, bool>) -> bool {
    let mut directory = directory_of(path);
    loop {
        if let Some(allows) = declaring.get(directory) {
            return *allows;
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
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        self.project_with_files(trees, &ProjectFiles::empty())
    }

    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        self.report(trees.iter().map(|(path, tree)| (path.clone(), self.found(path, tree))), files)
    }

    fn summaries(&self) -> Option<&dyn FileSummaries> {
        if self.reads_path { None } else { Some(self) }
    }
}

impl FileSummaries for FrameworkNodeCheck {
    fn summarize(&self, root: &SyntaxNode) -> String {
        encode(&self.found(ANY_PATH, root))
    }

    fn is_readable(&self, summary: &str) -> bool {
        decode::<Found>(summary).is_some()
    }

    fn join(&self, summaries: &BTreeMap<String, String>) -> Vec<ProjectMatch> {
        self.join_with_files(summaries, &ProjectFiles::empty())
    }

    fn join_with_files(&self, summaries: &BTreeMap<String, String>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let found = summaries.iter().filter_map(|(path, summary)| Some((path.clone(), decode::<Found>(summary)?)));
        self.report(found, files)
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
