//! Finding the project and answering file system questions about paths.

mod discovery;
mod cargo;
mod dotnet;
mod existence;
mod filesystem;
mod globs;
mod gradle;
mod jvm;
mod jvm_modules;
mod maven;
mod node;
mod python;
mod swift;

pub use discovery::FileSystemProjectDiscovery;
pub use existence::FilePathExistence;
pub use filesystem::FileSystemProjectInspection;
pub use jvm_modules::jvm_modules;
pub use python::source_roots as python_source_roots;
