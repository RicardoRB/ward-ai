//! What a rule is: its definition, the options and presets that tune it, and what a run returns.

pub mod architecture;
mod capability;
mod compiled;
mod definition;
mod fact_need;
mod glob;
mod option;
mod options_apply;
mod preset;
mod preset_version;
mod project_files;
mod result;
pub mod rust_version;
pub mod target_version;

pub use capability::RuleCapability;
pub use compiled::{CompiledRule, FileSummaries, RuleMatcher};
pub use definition::{RuleConfigurationError, RuleDefinition};
pub use fact_need::FactNeed;
pub use glob::{capture_glob, capture_names, exclude_glob, substitute_captures};
pub use option::{OptionValue, RuleOption, RuleOptionType};
pub use options_apply::apply_options;
pub use preset::RulePreset;
pub use preset_version::PresetVersion;
pub use project_files::{ProjectFiles, is_wanted, leads_to_wanted};
pub use result::{ProjectMatch, RuleExecutionError, RuleMatch, RuleNotRun, RuleRunResult};
