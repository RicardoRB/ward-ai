//! Application layer: orchestrates domain contracts, never names infrastructure.

mod rule_files;
mod check_provider;
mod checks;
mod frontend;

pub use check_provider::{AndroidCheckProvider, android_providers};
pub use frontend::AndroidXmlFrontend;
pub use rule_files::ANDROID_RULE_FILES;
