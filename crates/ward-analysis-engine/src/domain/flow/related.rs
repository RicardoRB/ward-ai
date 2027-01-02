//! The graphs around a unit, shared by the units of one dependency component.

use crate::domain::reads::ReadLog;
use std::sync::Arc;
use ward_analysis_api::domain::ir::ControlFlowGraph;

/// The graphs of the files a unit depends on, in path order. Every unit of one dependency component
/// reads one shared list, the graphs of the component's files, and skips its own graphs in it, so
/// no unit copies the graphs around it.
#[derive(Debug, Clone, Default)]
pub struct RelatedGraphs {
    all: Arc<[ControlFlowGraph]>,
    skipped: std::ops::Range<usize>,
    /// What notes the reads of a check; set on the views of a unit.
    log: ReadLog,
}

impl RelatedGraphs {
    /// The graphs `graphs`, none skipped.
    #[must_use]
    pub fn new(graphs: Vec<ControlFlowGraph>) -> Self {
        Self { all: graphs.into(), skipped: 0..0, log: ReadLog::default() }
    }

    /// The graphs of `all` except those at `skipped`, the unit's own.
    #[must_use]
    pub fn around(all: Arc<[ControlFlowGraph]>, skipped: std::ops::Range<usize>) -> Self {
        Self { all, skipped, log: ReadLog::default() }
    }

    /// These graphs, noting each read of them in `log`.
    #[must_use]
    pub(crate) fn logged(mut self, log: &ReadLog) -> Self {
        self.log = log.clone();
        self
    }

    /// The graphs, in order.
    pub fn iter(&self) -> impl Iterator<Item = &ControlFlowGraph> + Clone {
        self.log.graphs();
        self.all[..self.skipped.start].iter().chain(&self.all[self.skipped.end..])
    }

    /// How many graphs there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.all.len() - self.skipped.len()
    }

    /// Whether there is no graph.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The shared list and the place of the unit's own graphs in it.
    #[must_use]
    pub fn parts(&self) -> (&Arc<[ControlFlowGraph]>, std::ops::Range<usize>) {
        self.log.graphs();
        (&self.all, self.skipped.clone())
    }
}
