//! Application layer: loads rules, selects them with `ward-rules.toml` and runs them over units.

pub mod deprecation;
pub mod rule;
pub mod selection;
pub mod toml_error;
