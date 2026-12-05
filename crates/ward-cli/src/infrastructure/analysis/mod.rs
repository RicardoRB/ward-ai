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
mod file_cache;
mod java_functions;
mod jvm_dependencies;
mod kotlin_functions;
mod minimum_gates;
mod prompt_scans;
mod python_dependencies;
mod rust_dependencies;
mod rule_catalog;
mod rule_files_bundled;
mod rule_selection_file;
mod rule_files;
mod sources;
mod swift;
mod swift_functions;
mod unavailable;
mod vulnerability_databases;

pub use api_compat_gates::ApiCompatNativeGates;
pub use core_gates::{into_result, CoreNativeGates};
pub use coverage_gates::CoverageNativeGates;
pub use csharp_dependencies::CSharpDependencyAdapters;
pub use dependency_gates::{DependencyNativeGates, Locations};
pub use documents::NativeDocuments;
pub use engine_gates::EngineNativeGates;
pub use file_cache::FileAnalysisCaches;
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
