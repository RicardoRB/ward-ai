//! Checks of sizes, counts, coupling and other measures.
pub mod anonymous_lines;
pub mod class_coupling;
pub mod class_metrics;
pub mod data_class;
pub(crate) mod demeter_distance;
pub(crate) mod demeter_sources;
pub mod god_class;
pub mod law_of_demeter;
pub mod limits;
pub mod npath;
pub mod statement_counts;
pub mod usage_distance;
