//! The in-process gates. The `ward` and `ward-format` gates run on the rule engine and the
//! formatter; every other native gate reports itself as not available, never as passed.

mod api_compat_gates;
mod bundled_languages;
mod core_gates;
mod jdk_image;
mod coverage_gates;
mod csharp_dependencies;
mod dependency_gates;
mod documents;
mod engine_gates;
mod manifests;
mod file_cache;
mod file_watch;
mod csharp_functions;
mod java_functions;
mod jvm_dependencies;
mod jvm_types;
mod kotlin_functions;
mod minimum_gates;
mod mutation_gates;
mod prompt_scans;
mod node_dependencies;
mod node_types;
mod python_dependencies;
mod rust_dependencies;
mod rule_catalog;
mod rule_files_bundled;
#[cfg(test)]
mod catalog_contract;
#[cfg(test)]
mod rule_reference;
mod rule_selection_file;
mod architecture_file;
mod rule_files;
mod sources;
mod swift;
mod rust_functions;
mod swift_functions;
mod unavailable;
mod vulnerability_databases;
mod timings;
mod xcode_test_gate;

pub use api_compat_gates::ApiCompatNativeGates;
pub use core_gates::{into_result, CoreNativeGates};
pub use coverage_gates::CoverageNativeGates;
pub use csharp_dependencies::CSharpDependencyAdapters;
pub use dependency_gates::{DependencyNativeGates, Locations};
pub use documents::NativeDocuments;
pub use engine_gates::EngineNativeGates;
pub use manifests::FileSystemManifests;
pub use file_cache::FileAnalysisCaches;
pub use file_watch::WatchedFiles;
pub use timings::{RecordedWork, RunTimings};
pub use node_dependencies::NodeDependencyAdapters;
pub use jvm_types::JvmTypeFactsAdapters;
pub use node_types::NodeTypeFactsAdapters;
pub use python_dependencies::PythonDependencyAdapters;
pub use rust_dependencies::RustDependencyAdapters;
pub use prompt_scans::NativePromptScans;
pub use bundled_languages::bundled_toolkit;
pub use rule_catalog::bundled_catalog;
pub use rule_files::FileSystemRuleConfigurations;
pub use rule_selection_file::FileRuleSelection;
pub use sources::FileSystemSourceUnits;
pub use unavailable::UnavailableNativeGates;
pub use vulnerability_databases::NativeVulnerabilityDatabases;
