//! The in-process gates. The `ward` and `ward-format` gates run on the rule engine and the
//! formatter; every other native gate reports itself as not available, never as passed.

mod core_gates;
mod coverage_gates;
mod dependency_gates;
mod documents;
mod engine_gates;
mod python_rules;
mod rule_files;
mod sources;
mod unavailable;

pub use core_gates::{into_result, CoreNativeGates};
pub use coverage_gates::CoverageNativeGates;
pub use dependency_gates::{DependencyNativeGates, Locations};
pub use documents::NativeDocuments;
pub use engine_gates::EngineNativeGates;
pub use python_rules::python_toolkit;
pub use rule_files::FileSystemRuleConfigurations;
pub use sources::FileSystemSourceUnits;
pub use unavailable::UnavailableNativeGates;
