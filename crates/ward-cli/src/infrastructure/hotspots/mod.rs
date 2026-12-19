//! The adapters of `ward hotspots`: the history from Git and the complexity from the analysers.

mod complexity;
mod git;

pub use complexity::SourceComplexity;
pub use git::GitChangeHistory;
