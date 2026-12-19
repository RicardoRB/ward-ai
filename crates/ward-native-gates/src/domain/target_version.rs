//! The port that says which language version a source file targets (#1233).

use std::path::Path;
use ward_analysis_api::domain::ir::AnalysisLanguage;

/// The language version a source file targets, as its project or member declares it.
pub trait TargetVersions {
    /// The version of `language` that the build file nearest to `file` (a path relative to
    /// `root`) declares, as `target_version::parse` numbers it; none when no build file does.
    fn detect(&self, root: &Path, language: AnalysisLanguage, file: &str) -> Option<u32>;
}
