//! Application layer: orchestrates domain contracts, never names infrastructure.

mod check_provider;
mod frontend;

pub use check_provider::{AndroidCheckProvider, android_providers};
pub use frontend::AndroidXmlFrontend;
