//! Application layer: orchestrates domain contracts, never names infrastructure.
mod rule_files;
pub mod checks;
pub mod outside;
pub mod project_facts;
pub use rule_files::NODE_RULE_FILES;
