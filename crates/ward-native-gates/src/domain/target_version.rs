//! The port that says which language version a source file targets (#1233).

use std::path::Path;
use ward_analysis_api::domain::ir::AnalysisLanguage;

/// The language version a source file targets, as its project or member declares it.
pub trait TargetVersions {
    /// The version of `language` that the build file nearest to `file` (a path relative to
    /// `root`) declares, as `target_version::parse` numbers it; none when no build file does.
    fn detect(&self, root: &Path, language: AnalysisLanguage, file: &str) -> Option<u32>;

    /// Whether the TypeScript or JavaScript at `file` is compiled or run as CommonJS, so it has no
    /// `import.meta` and its relative imports need no extension (#1369).
    fn is_commonjs(&self, _root: &Path, _file: &str) -> bool {
        false
    }

    /// Whether the compiler settings of `file` leave out the `at` method of arrays and strings
    /// (#1369).
    fn lacks_at_method(&self, _root: &Path, _file: &str) -> bool {
        false
    }
}
