//! The `coverage` and `crap` gates: they read the coverage reports a test run wrote.

mod crap;
mod gate;
mod ports;
mod reports;

pub use crap::{CrapGate, CrapSettings};
pub use gate::{CoverageGate, CoverageSettings};
pub use ports::{CoverageFiles, FunctionMeasures, SourceFile, SourceListing};

#[cfg(test)]
mod tests;
