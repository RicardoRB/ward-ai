//! The `dependency-trust` gate: declared names no registry knows, and versions published too recently.

mod gate;
mod registries;
mod scan;

pub use gate::TrustGate;
pub use scan::{TrustOptions, TrustScan};

#[cfg(test)]
mod tests;
