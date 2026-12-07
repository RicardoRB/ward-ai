//! Application layer: orchestrates domain contracts, never names infrastructure.

mod rule_files;
pub mod checks;
pub use rule_files::RUST_RULE_FILES;
