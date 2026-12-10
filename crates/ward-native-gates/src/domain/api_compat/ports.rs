//! What the `api-compat` gate needs from the outside: Git revisions, the working tree, and the
//! reader of the API of source files.

use ward_analysis_api::domain::api::{ApiSurfaceError, ApiType};
use ward_analysis_api::domain::ir::SourceUnit;
use std::path::Path;

/// A file of a revision could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionReadError(pub String);

/// The files of one commit.
pub trait RevisionSnapshot {
    /// The text of `path`, `None` when the commit has no such file.
    ///
    /// # Errors
    /// Fails when the file exists and cannot be read.
    fn read(&self, path: &str) -> Result<Option<String>, RevisionReadError>;

    /// The files under `directory` (empty for the project root), relative to it, sorted.
    fn files(&self, directory: &str) -> Vec<String>;
}

/// Git revisions of the project.
pub trait RevisionFiles {
    /// The commit `revision` names.
    fn resolve(&self, root: &Path, revision: &str) -> Option<String>;

    /// The tags whose commit is an ancestor of `commit` (or is it).
    fn tags_reachable_from(&self, root: &Path, commit: &str) -> Vec<String>;

    /// The tags that point at `commit`.
    fn tags_at(&self, root: &Path, commit: &str) -> Vec<String>;

    /// Whether the repository is a shallow clone.
    fn is_shallow(&self, root: &Path) -> bool;

    /// The files of `commit`.
    fn open(&self, root: &Path, commit: &str) -> Box<dyn RevisionSnapshot>;
}

/// The files of the working tree.
pub trait WorkingFiles {
    /// The files under `directory` of `root`, relative to it, sorted.
    fn files(&self, root: &Path, directory: &str) -> Vec<String>;

    /// The text of `path` under `root`.
    fn read(&self, root: &Path, path: &str) -> Option<String>;
}

/// Reads the API of source files.
pub trait ApiSurfaces {
    /// The types of `units`.
    ///
    /// # Errors
    /// Fails on the first file whose API cannot be read.
    fn read(&self, root: &Path, units: &[SourceUnit]) -> Result<Vec<ApiType>, ApiSurfaceError>;
}
