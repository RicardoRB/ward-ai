//! Parses a unit once, however many rules read it.
use std::cell::OnceCell;

use super::collector::RuleRunCollector;
use super::frontend::FrontendSupport;
use crate::domain::rule::RuleExecutionError;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// The tree of one unit, parsed on first use. A unit that does not parse gives its first diagnostic
/// as one finding, and no rule runs on it; a unit whose frontend panics is an execution error.
#[derive(Default)]
pub(super) struct UnitTree {
    parsed: OnceCell<Option<SyntaxNode>>,
}

impl UnitTree {
    /// The tree that the preparation already parsed, without a diagnostic; none parses on first use.
    pub(super) fn holding(tree: Option<SyntaxNode>) -> Self {
        Self { parsed: tree.map_or_else(OnceCell::new, |tree| OnceCell::from(Some(tree))) }
    }

    /// The tree, when the unit was parsed and did not fail.
    pub(super) fn into_tree(self) -> Option<SyntaxNode> {
        self.parsed.into_inner().flatten()
    }

    pub(super) fn get(
        &mut self,
        unit: &SourceUnit,
        support: &FrontendSupport,
        collector: &mut RuleRunCollector,
    ) -> Option<&SyntaxNode> {
        self.parsed
            .get_or_init(|| parse_once(unit, support, collector))
            .as_ref()
    }
}

fn parse_once(
    unit: &SourceUnit,
    support: &FrontendSupport,
    collector: &mut RuleRunCollector,
) -> Option<SyntaxNode> {
    let Some(result) = support.parse(unit) else {
        collector.record_error(unparsed_error(unit.path()));
        collector.panicked = true;
        return None;
    };
    match result.diagnostics.into_iter().next() {
        Some(first) => {
            log::trace!("event=syntax-error language={:?}", unit.language());
            collector.finding(first);
            None
        }
        None => Some(result.tree),
    }
}

/// The error of the file at `path` when its frontend panics on it.
pub(super) fn unparsed_error(path: &str) -> RuleExecutionError {
    RuleExecutionError { rule_id: None, path: Some(path.to_owned()), reason: "the unit could not be parsed".to_owned() }
}
