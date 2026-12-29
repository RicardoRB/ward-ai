//! Application layer: orchestrates domain contracts, never names infrastructure.
mod rule_files;
pub mod checks;
pub mod project_flow;
pub mod types;
pub use rule_files::SWIFT_RULE_FILES;
