//! The `ward` gate: runs the selected analysis rules over the project's source units.

mod gate;
mod ports;
mod results;

pub use gate::{listed_with_file, AnalysisGate};
pub use ports::{RuleConfigurationFiles, RuleToolkit, SourceUnits};
