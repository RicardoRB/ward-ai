//! The lines every commit of a repository added, for the history scan of the `secrets` gate.

use std::path::Path;

/// One added line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedLine {
    /// The 1-based line number in the file as the commit left it.
    pub number: u32,
    /// The text of the line, without its terminator.
    pub text: String,
}

/// The lines one commit added to one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryPatch {
    /// The short id of the commit.
    pub commit: String,
    /// The root-relative path of the file, with `/` separators.
    pub path: String,
    pub lines: Vec<AddedLine>,
}

/// The history cannot be read, a shallow clone included. The message holds no source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryUnavailable(pub String);

/// Port that yields the added lines of the commits of a repository.
pub trait GitHistory {
    /// Hands the added lines of every commit reachable from any ref to `sink`, in batches, newest
    /// commit first. A merge commit adds no lines. Nothing is read from a remote.
    ///
    /// `since` is an ISO date (`2026-01-01`): only commits made on or after that day.
    ///
    /// # Errors
    /// Fails when the history cannot be read.
    fn patches(&self, root: &Path, since: Option<&str>, sink: &mut dyn FnMut(Vec<HistoryPatch>)) -> Result<(), HistoryUnavailable>;
}
