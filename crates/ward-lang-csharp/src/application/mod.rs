//! Application layer: orchestrates domain contracts, never names infrastructure.

mod rule_files;
pub mod checks;
pub mod type_declarations;
pub use rule_files::CSHARP_RULE_FILES;
