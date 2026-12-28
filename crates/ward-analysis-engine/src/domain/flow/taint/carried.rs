//! The taint of one write: the source it came from, the steps from that source to the write, and
//! the steps on the way that the analysis assumed rather than proved.

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::FlowStep;

/// What the analysis knows of one tainted write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Taint {
    /// The name of the source.
    pub source: String,
    /// The steps up to and including this write, in order.
    pub path: Vec<FlowStep>,
    /// Why the flow is not proven, sorted and without repeats; empty when it is.
    pub assumptions: Vec<String>,
}

impl Taint {
    pub(super) fn new(source: impl Into<String>, path: Vec<FlowStep>, assumptions: &[String]) -> Self {
        Self {
            source: source.into(),
            path,
            assumptions: assumptions
                .iter()
                .cloned()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
        }
    }

    /// Whether every step of the flow was resolved.
    pub(super) fn proven(&self) -> bool {
        self.assumptions.is_empty()
    }

    /// This taint with more assumptions.
    pub(super) fn assuming(self, more: &[String]) -> Self {
        if more.is_empty() {
            return self;
        }
        let mut all = self.assumptions;
        all.extend(more.iter().cloned());
        Self::new(self.source, self.path, &all)
    }

    /// This taint with a longer path and the given extra assumptions.
    pub(super) fn extended(&self, step: FlowStep, more: &[String]) -> Self {
        let mut longer = self.path.clone();
        longer.push(step);
        Self::new(self.source.clone(), longer, &self.assumptions).assuming(more)
    }

    /// The better of two taints of one place: a proven one before an assumed one, else the first.
    pub(super) fn better(first: Self, second: Self) -> Self {
        if first.proven() || !second.proven() {
            first
        } else {
            second
        }
    }
}

/// The best of `taints`, as `Taint::better` folds them.
pub(super) fn best(taints: impl IntoIterator<Item = Taint>) -> Option<Taint> {
    let mut taints = taints.into_iter();
    let mut chosen = taints.next()?;
    // nothing replaces a proven taint, so the rest of a long list is not copied
    while !chosen.proven() {
        let Some(next) = taints.next() else { break };
        chosen = Taint::better(chosen, next);
    }
    Some(chosen)
}
