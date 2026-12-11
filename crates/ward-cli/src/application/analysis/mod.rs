//! The `ward` gate: runs the selected analysis rules over the project's source units.

mod gate;
mod ports;
mod results;
mod suppressed;

pub use gate::{listed_with_file, AnalysisGate};
pub use ports::{AnalysisCaches, ArchitectureFile, DependencyAdapters, LanguageTypeFacts, ProjectManifests, ProjectReads, RuleConfigurationFiles, RuleToolkit, SourceUnits, TypeFactsAdapters};
