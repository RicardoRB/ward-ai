//! Parses a unit once, however many rules read it.
use super::collector::RuleRunCollector;
use super::frontend::FrontendSupport;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// The tree of one unit, parsed on first use. A unit that does not parse gives its first diagnostic
/// as one finding, and no rule runs on it.
#[derive(Default)]
pub(super) struct UnitTree {
    parsed: Option<Option<SyntaxNode>>,
}

impl UnitTree {
    pub(super) fn get(
        &mut self,
        unit: &SourceUnit,
        support: &FrontendSupport,
        collector: &mut RuleRunCollector,
    ) -> Option<&SyntaxNode> {
        self.parsed
            .get_or_insert_with(|| parse_once(unit, support, collector))
            .as_ref()
    }
}

fn parse_once(
    unit: &SourceUnit,
    support: &FrontendSupport,
    collector: &mut RuleRunCollector,
) -> Option<SyntaxNode> {
    let result = support.frontend().parse(unit);
    match result.diagnostics.into_iter().next() {
        Some(first) => {
            log::debug!("event=syntax-error language={:?}", unit.language());
            collector.finding(first);
            None
        }
        None => Some(result.tree),
    }
}
