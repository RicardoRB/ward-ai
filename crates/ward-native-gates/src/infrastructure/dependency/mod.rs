//! Readers of the dependency inventory, one per package manager.

pub mod cargo;
pub mod dotnet;
pub mod gradle;
pub mod maven;
pub mod node;
pub mod python;
pub mod swift;
pub use lock_files::repository_root;
pub use toolchains::ToolchainDependencies;

mod globs;
mod lock_files;
mod locked;
#[cfg(test)]
mod scratch_project;
pub mod resolving;
mod tool_run;
mod toolchains;
