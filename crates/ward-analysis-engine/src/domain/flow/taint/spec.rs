//! The sources, sinks, sanitizers and propagators of one or more taint specification files.

use super::entry::TaintEntry;

/// The entries of a taint specification.
#[derive(Debug, Clone, Default)]
pub struct TaintSpec {
    /// The entries that introduce untrusted values.
    pub sources: Vec<TaintEntry>,
    /// The entries that must not receive untrusted values in their guarded arguments.
    pub sinks: Vec<TaintEntry>,
    /// The entries whose results are clean.
    pub sanitizers: Vec<TaintEntry>,
    /// The entries that carry taint to their results.
    pub propagators: Vec<TaintEntry>,
}

impl TaintSpec {
    /// Joins specifications, keeping the entries of each in file order.
    #[must_use]
    pub fn combine(specs: &[Self]) -> Self {
        let mut all = Self::default();
        for spec in specs {
            all.sources.extend(spec.sources.iter().cloned());
            all.sinks.extend(spec.sinks.iter().cloned());
            all.sanitizers.extend(spec.sanitizers.iter().cloned());
            all.propagators.extend(spec.propagators.iter().cloned());
        }
        all
    }
}
