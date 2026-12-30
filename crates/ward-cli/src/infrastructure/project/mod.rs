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
mod members;
mod maven;
mod node;
mod python;
mod swift;
mod walk;

pub use cargo::members as cargo_members;
pub use cargo::package_name as cargo_package_name;
pub use cargo::MANIFEST as CARGO_MANIFEST;
pub use dotnet::build_settings as dotnet_build_settings;
pub use dotnet::owning_build as dotnet_owning_build;
pub use dotnet::project_settings as dotnet_project_settings;
pub use node::has_sources as has_node_sources;
pub use node::planned_members as node_members;
pub use node::project_at as node_project_at;
pub use node::workspace_members as node_workspace_members;
pub use discovery::FileSystemProjectDiscovery;
pub use members::build_members;
pub use existence::FilePathExistence;
pub use filesystem::FileSystemProjectInspection;
pub use gradle::script_file as gradle_script;
pub use gradle::settings_file as gradle_settings;
pub use jvm_modules::{applies_jvm, gradle_android_modules, gradle_kotlin_modules, gradle_skipped_modules, has_kotlin_sources, maven_java_modules, maven_skipped_modules, jvm_modules};
pub use ward_native_gates::infrastructure::target_version::{gradle_release, java_release, maven_release, FileTargetVersions};
pub use python::source_roots as python_source_roots;
