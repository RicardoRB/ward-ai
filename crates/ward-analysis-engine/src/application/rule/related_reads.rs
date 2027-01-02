//! Verify mode: every read that a check makes of a file that is not its unit is compared with what
//! the key of the unit holds, so that a check that starts to read something more fails by name
//! instead of giving an outdated result after an edit. The views note each read where it passes
//! (see `domain/reads`). What is read of a syntax tree cannot be noted field by field, so a rule
//! of a unit that has read a tree also runs over the same trees with every node moved to another
//! place, which no key holds, and must match the same.

use super::read_keys::tree_digest;
use super::related::Related;
use crate::domain::check::UnitViews;
use crate::domain::flow::taint::{FileSurface, ProjectCalls, may_vouch, slim};
use crate::domain::reads::{ReadItem, ReadLog, RelatedRead};
use crate::domain::rule::{RuleCapability, RuleDefinition, RuleMatch};
use ward_analysis_api::application::sha256_bytes;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::AnalysisFailed;

/// One read of a related file by a check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedRead {
    /// The id of the rule whose check read.
    pub check: String,
    /// The path of the unit the check ran on.
    pub unit: String,
    /// The path of the file read; empty when the read is not of one file.
    pub file: String,
    /// What was read.
    pub item: &'static str,
}

/// Told each read of a related file.
pub type ReadWatch = dyn Fn(&ObservedRead) + Send + Sync;

type Matches = Result<Vec<RuleMatch>, AnalysisFailed>;

/// The views as `views`, with the nodes of the related trees at other places.
pub(super) fn moved(mut views: UnitViews) -> UnitViews {
    if let Some(flow) = views.flow.as_mut() {
        flow.files = flow.files.moved();
    }
    views
}

/// The reads of the checks of one unit, compared with its key.
pub(super) struct Verified<'a> {
    related: &'a Related,
    watch: Option<&'a ReadWatch>,
    unit: &'a SourceUnit,
    /// The files whose trees some check of the unit has read. What one check computes from a tree,
    /// another may read without asking for the tree, so every later rule is run again.
    trees: Vec<String>,
}

impl<'a> Verified<'a> {
    pub(super) fn new(related: &'a Related, watch: Option<&'a ReadWatch>, unit: &'a SourceUnit) -> Self {
        Self { related, watch, unit, trees: Vec::new() }
    }

    /// Fails when `rule`, which noted its reads in `log` and gave `matches`, read something that
    /// the key of the unit does not hold; `again` runs it over the moved trees.
    ///
    /// # Panics
    ///
    /// Then, naming the rule, the file and what was read.
    pub(super) fn check(&mut self, rule: &RuleDefinition, log: &ReadLog, (matches, again): (&Matches, &dyn Fn() -> Matches)) {
        for read in log.take() {
            self.observe(rule, &read);
        }
        if !self.trees.is_empty() {
            assert!(
                sorted(matches) == sorted(&again()),
                "related reads: check {} of {} read the places of the nodes of a related file ({}), which the key of {} does not hold",
                rule.id(),
                self.unit.path(),
                self.trees.join(", "),
                self.unit.path()
            );
        }
    }

    fn observe(&mut self, rule: &RuleDefinition, read: &RelatedRead) {
        if let Some(watch) = self.watch {
            watch(&ObservedRead { check: rule.id().to_owned(), unit: self.unit.path().to_owned(), file: read.file.clone(), item: read.item.name() });
        }
        if matches!(read.item, ReadItem::Tree(_)) && !self.trees.contains(&read.file) {
            self.trees.push(read.file.clone());
        }
        let file = if read.file.is_empty() { "the project".to_owned() } else { format!("the related file {}", read.file) };
        assert!(
            self.related.holds(self.unit, rule.capability(), read),
            "related reads: check {} of {} read the {} of {file}, which the key of {} does not hold",
            rule.id(),
            self.unit.path(),
            read.item.name(),
            self.unit.path()
        );
    }
}

/// The matches in an order of their own, as a check may give them in any.
fn sorted(matches: &Matches) -> Vec<String> {
    let mut found = matches.as_ref().map_or_else(|failed| vec![format!("{failed:?}")], |matches| matches.iter().map(|found| format!("{found:?}")).collect());
    found.sort_unstable();
    found
}

impl Related {
    /// Whether the key of `unit` holds what `read` gave a rule of `capability`.
    fn holds(&self, unit: &SourceUnit, capability: RuleCapability, read: &RelatedRead) -> bool {
        let closure = self.closure_at(unit.path());
        let id = self.ids.get(&read.file).copied().filter(|id| closure.contains(id));
        match &read.item {
            // The digests of the closure hold the names of its files.
            ReadItem::Path => id.is_some(),
            // Only a run without a taint rule that reads other files keys on texts.
            ReadItem::Text => false,
            // The digest of what the type facts read of the file holds them.
            ReadItem::DeclaredNames => id.is_some_and(|id| self.facts[id as usize].is_some()),
            ReadItem::Tree(tree) => id.is_some_and(|id| self.tree_digests[id as usize].as_deref() == Some(tree_digest(tree).as_str())) && self.trees_digest(unit.path()).is_some(),
            // The read surfaces hold what the taint rules read of graphs, and no other check's.
            ReadItem::Graphs => capability == RuleCapability::Taint && self.holds_the_files_around(unit.path(), &closure),
            // No digest of TypeScript or JavaScript covers what these give.
            ReadItem::ProjectClassBases | ReadItem::ProjectModules => !matches!(unit.language(), AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript),
        }
    }

    /// Whether the key holds the files that depend on those the unit at `path` reads, when their
    /// graphs are handed out too: it does when it reads whole bodies.
    fn holds_the_files_around(&self, path: &str, closure: &[u32]) -> bool {
        let Some(&id) = self.ids.get(path) else { return true };
        let graphs = |file: u32| self.graphs[file as usize].as_slice();
        let around = may_vouch(&slim(graphs(id))) || closure.iter().any(|file| may_vouch(graphs(*file)));
        let whole = |file: u32| FileSurface::of(graphs(file), &ProjectCalls::default(), sha256_bytes).whole();
        !around || self.dependents_around(path, closure).is_empty() || whole(id) || closure.iter().any(|file| whole(*file))
    }
}

#[cfg(test)]
mod tests;
