//! Formats the project's source files with the native formatters, for `ward format`. Each file's
//! settings come from its `.editorconfig`, and a file is written only when its formatted output
//! passes every safety check.

use super::evaluator;
use super::outcome::FormatFileOutcome;
use super::target_paths;
use crate::domain::config::WardError;
use crate::domain::format::{FormatExclusions, FormatTarget, FormatTargets, SourceReader, SourceSink};
use crate::domain::paths;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::format::FormatOption;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::FormatterRegistry;

/// The use case behind `ward format`.
pub struct FormatService {
    registry: FormatterRegistry,
    targets: Box<dyn FormatTargets>,
    exclusions: Box<dyn FormatExclusions>,
    reader: Box<dyn SourceReader>,
    sink: Box<dyn SourceSink>,
}

impl FormatService {
    /// The service over the formatters, the file selection and the file adapters.
    #[must_use]
    pub fn new(registry: FormatterRegistry, targets: Box<dyn FormatTargets>, exclusions: Box<dyn FormatExclusions>, reader: Box<dyn SourceReader>, sink: Box<dyn SourceSink>) -> Self {
        Self { registry, targets, exclusions, reader, sink }
    }

    /// Formats the files under the given paths, or every selected file of the project when no path
    /// is given.
    ///
    /// The project root is found from the working directory, so a run from a
    /// subdirectory reads the root settings and selects the same files. Relative paths are
    /// resolved against the working directory, and every path must lie inside the project.
    ///
    /// # Errors
    /// Fails when a path lies outside the project or matches no file, or a setting is invalid.
    pub fn format(&self, directory: &Path, named: &[PathBuf], write: bool) -> Result<Vec<FormatFileOutcome>, WardError> {
        let root = self.targets.project_root(directory);
        let base = paths::normalize(&std::path::absolute(directory).unwrap_or_else(|_| directory.to_path_buf()));
        let resolved: Vec<PathBuf> = named.iter().map(|path| base.join(path)).collect();
        let all = self.selectable(&root)?;
        let selected = if named.is_empty() { all } else { target_paths::select(&root, &all, &resolved)? };
        Ok(selected.iter().map(|target| self.process(&root, target, write)).collect())
    }

    /// The outcome of each selected file of `root` without writing anything: the files of `focus`
    /// (root-relative paths), or every selected file when it is empty. Used by the `ward-format`
    /// gate.
    ///
    /// # Errors
    /// Fails when a setting is invalid or the project cannot be listed.
    pub fn check(&self, root: &Path, focus: &[String]) -> Result<Vec<FormatFileOutcome>, WardError> {
        let all = self.selectable(root)?;
        let selected = all.iter().filter(|target| focus.is_empty() || focus.contains(&target.relative_path));
        Ok(selected.map(|target| self.process(root, target, false)).collect())
    }

    /// The files of the project that the settings select, less those of `[exclude] paths`.
    fn selectable(&self, root: &Path) -> Result<Vec<FormatTarget>, WardError> {
        let all = self.targets.select(root, &self.declared_options())?;
        let before = all.len();
        let kept = self.exclusions.retain(root, all)?;
        if kept.len() < before {
            log::info!("event=source-skipped reason=excluded files={}", before - kept.len());
        }
        Ok(kept)
    }

    fn process(&self, root: &Path, target: &FormatTarget, write: bool) -> FormatFileOutcome {
        let outcome = match self.registry.find(target.language) {
            Some(entry) => evaluator::process(root, target, entry, (self.reader.as_ref(), self.sink.as_ref()), write),
            None => FormatFileOutcome::new(&target.relative_path, super::Verdict::Failed, 0, &format!("No formatter for {:?}.", target.language)),
        };
        log::trace!("event=format-file verdict={}", outcome.verdict.id());
        outcome
    }

    fn declared_options(&self) -> BTreeMap<AnalysisLanguage, Vec<FormatOption>> {
        self.registry
            .languages()
            .filter_map(|language| self.registry.find(language).map(|entry| (language, entry.formatter.options())))
            .collect()
    }
}
