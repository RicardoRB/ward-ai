//! Crate `ward-frontend`: mirrors the Maven module of the same name.
#![forbid(unsafe_code)]

pub mod application;
pub mod domain;
pub mod infrastructure;

/// The TypeScript and JavaScript frontends, for a language crate that parses a fragment of text (a
/// check that reads the code inside a comment) without naming the infrastructure layer.
pub use infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
