//! Infrastructure layer: adapters that implement domain ports.
pub mod csharp;
pub mod format;
pub mod java;
pub mod kotlin;
pub mod python;
pub mod swift;
pub mod rust;
pub mod repair_examples;
#[cfg(test)]
mod piece_count_tests;
