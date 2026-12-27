//! Infrastructure layer: adapters that implement domain ports.
pub mod csharp;
pub mod format;
pub mod java;
pub mod kotlin;
pub mod python;
pub mod swift;
pub mod vue;
pub mod rust;
pub(crate) mod rebuilt;
pub(crate) mod repair;
pub mod repair_examples;
pub(crate) mod measure;
#[cfg(test)]
mod piece_count_tests;
mod source;
pub(crate) mod syntax_error;
pub mod typescript;
