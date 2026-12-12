//! What the coverage gates need from the outside.

use crate::domain::coverage::{Function, LineHits};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The report files of a project.
pub trait CoverageFiles {
    /// The root and the folders below it that may hold a module.
    fn module_directories(&self, root: &Path) -> Vec<PathBuf>;
    /// The files under `root` whose relative path matches `glob`, sorted.
    fn matching(&self, root: &Path, glob: &str) -> Vec<PathBuf>;
    fn is_file(&self, file: &Path) -> bool;
    fn modified(&self, file: &Path) -> SystemTime;
    /// The lines of the report at `path`.
    ///
    /// # Errors
    /// Fails with a message that names the report.
    fn read(&self, path: &Path) -> Result<LineHits, String>;
}

/// A source file of the project: root-relative path and text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub path: String,
    pub text: String,
}

pub trait SourceListing {
    /// The source files of every language Ward analyses.
    fn sources(&self, root: &Path) -> Vec<SourceFile>;

    /// The directories of the members the build declares (the crates of a Cargo workspace, the
    /// modules of a Maven or Gradle build, the projects of a .NET solution); `None` when the
    /// project has no member model, so every file counts.
    fn members(&self, _root: &Path) -> Option<Vec<PathBuf>> {
        None
    }
}

/// The functions of a source file, with their complexity.
pub trait FunctionMeasures {
    /// `None` when no frontend handles the file; `Err` when it cannot be parsed.
    ///
    /// # Errors
    /// Fails when the file has syntax errors.
    fn functions(&self, file: &SourceFile) -> Result<Option<Vec<Function>>, String>;
}
