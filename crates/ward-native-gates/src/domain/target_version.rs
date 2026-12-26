//! The port that says which language version a source file targets (#1233).

use std::path::Path;
use ward_analysis_api::domain::ir::AnalysisLanguage;

/// The language version a source file targets, as its project or member declares it.
pub trait TargetVersions {
    /// The version of `language` that the build file nearest to `file` (a path relative to
    /// `root`) declares, as `target_version::parse` numbers it; none when no build file does.
    fn detect(&self, root: &Path, language: AnalysisLanguage, file: &str) -> Option<u32>;

    /// What the module system and library settings under `root` say, for one pass over the
    /// findings of a run: it reads each config once and sees no later edit.
    fn compile_settings(&self, _root: &Path) -> Box<dyn CompileSettings> {
        Box::new(NoSettings)
    }
}

/// What the files of a project are compiled to.
pub trait CompileSettings {
    /// Whether the TypeScript or JavaScript at `file` is compiled or run as CommonJS, so it has no
    /// `import.meta` and its relative imports need no extension (#1369).
    fn is_commonjs(&mut self, _file: &str) -> bool {
        false
    }

    /// Whether the compiler settings of `file` leave out the `at` method of arrays and strings
    /// (#1369).
    fn lacks_at_method(&mut self, _file: &str) -> bool {
        false
    }
}

/// A project that declares nothing about how it is compiled.
pub struct NoSettings;

impl CompileSettings for NoSettings {}
