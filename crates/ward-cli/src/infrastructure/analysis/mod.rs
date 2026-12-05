//! The in-process gates. The `ward` and `ward-format` gates run on the rule engine and the
//! formatter; every other native gate reports itself as not available, never as passed.

mod core_gates;
mod engine_gates;
mod python_rules;
mod rule_catalog;
mod rule_files_bundled;
mod rule_selection_file;
mod rule_files;
mod sources;
mod unavailable;

pub use core_gates::{into_result, CoreNativeGates};
pub use engine_gates::EngineNativeGates;
pub use python_rules::python_toolkit;
pub use rule_catalog::bundled_catalog;
pub use rule_files::FileSystemRuleConfigurations;
pub use rule_selection_file::FileRuleSelection;
pub use sources::FileSystemSourceUnits;
pub use unavailable::UnavailableNativeGates;
