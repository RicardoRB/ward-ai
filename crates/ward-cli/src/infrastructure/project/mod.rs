//! Finding the project and answering file system questions about paths.

mod existence;
mod filesystem;
mod python;

pub use existence::FilePathExistence;
pub use filesystem::FileSystemProjectInspection;
