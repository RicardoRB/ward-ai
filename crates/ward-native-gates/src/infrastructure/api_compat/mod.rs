//! Adapters of the `api-compat` gate: Git through the `git` program, and the file system.

mod git;
mod working;

pub use git::GitRevisionFiles;
pub use working::FileSystemWorkingFiles;
