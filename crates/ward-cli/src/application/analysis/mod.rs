//! The `ward` gate: runs the selected analysis rules over the project's source units.

mod gate;
mod ports;
mod results;

pub use gate::AnalysisGate;
pub use ports::{ProjectManifests, ProjectReads, RuleConfigurationFiles, RuleToolkit, SourceUnits};
