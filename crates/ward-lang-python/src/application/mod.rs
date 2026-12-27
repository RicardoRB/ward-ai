//! Application layer: orchestrates domain contracts, never names infrastructure.

mod rule_files;
pub mod checks;
pub mod project_facts;
pub use rule_files::PYTHON_RULE_FILES;
