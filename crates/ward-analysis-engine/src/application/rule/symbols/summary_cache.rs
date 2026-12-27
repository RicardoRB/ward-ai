//! The per-file summaries of the symbols stage, read from the stored file entries (see
//! `file_entry`), so an edit summarizes only the edited file and the stage recomputes the
//! cross-file join.

use crate::application::rule::file_entry::{Entries, Store};
use crate::application::rule::frontend::FrontendSupport;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{FileSummary, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;

/// What the summaries of a run cost: files summarized and files read from the cache.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SummaryWork {
    /// Files parsed and summarized in this run.
    pub summarized: usize,
    /// Files whose summary came from the cache.
    pub cached: usize,
}

/// The summary of each unit that has one, from the cache when the file is unchanged.
pub(in crate::application::rule) fn summaries(
    store: Store,
    units: &[SourceUnit],
    frontends: &[FrontendSupport],
    dependencies: &[DependencySupport],
) -> (BTreeMap<String, FileSummary>, SummaryWork) {
    let entries = Entries::new(frontends, dependencies, Some(store));
    let mut found = BTreeMap::new();
    let mut work = SummaryWork::default();
    for unit in units {
        let Some((summary, parsed)) = entries.summary(unit) else { continue };
        work.summarized += usize::from(parsed);
        work.cached += usize::from(!parsed);
        if let Some(summary) = summary {
            found.insert(unit.path().to_owned(), summary);
        }
    }
    log::debug!("event=symbols-summary-cache summarized={} cached={}", work.summarized, work.cached);
    (found, work)
}
