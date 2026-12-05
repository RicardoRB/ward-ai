//! Finding the project and answering file system questions about paths.

mod discovery;
mod existence;
mod filesystem;
mod python;

pub use discovery::FileSystemProjectDiscovery;
pub use existence::FilePathExistence;
pub use filesystem::FileSystemProjectInspection;
