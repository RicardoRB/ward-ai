//! What the OpenAPI gates need from the working tree, from Git and from the clock.

use std::path::Path;
use ward_lang_openapi::domain::breaking::CivilDate;

/// The files of the project working tree.
pub trait ProjectFiles {
    /// Whether the regular file `path`, relative to `root`, exists.
    fn exists(&self, root: &Path, path: &str) -> bool;

    /// The text of `path`, relative to `root`; none when the file does not exist, cannot be read or
    /// lies outside `root`.
    fn read(&self, root: &Path, path: &str) -> Option<String>;
}

/// Git could not read a file that exists at the revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionReadError;

/// Files as they were at a commit; it never fetches or writes.
pub trait RevisionFiles {
    /// The commit `revision` names in `root`.
    fn resolve(&self, root: &Path, revision: &str) -> Option<String>;

    /// The merge base of `first` and `second`.
    fn merge_base(&self, root: &Path, first: &str, second: &str) -> Option<String>;

    /// Whether `path`, relative to `root`, exists at `commit`.
    fn exists(&self, root: &Path, commit: &str, path: &str) -> bool;

    /// The text of `path` at `commit`; none when it does not exist there.
    ///
    /// # Errors
    /// Fails when the file exists at the commit but Git cannot read it.
    fn read(&self, root: &Path, commit: &str, path: &str) -> Result<Option<String>, RevisionReadError>;
}

/// The date that dates the sunsets of an API.
pub trait Clock {
    /// Today, in UTC; none when the clock holds a date that cannot be written.
    fn today(&self) -> Option<CivilDate>;
}
