//! Reports each value from a source that reaches a sink argument, with its path and confidence.
//! The message may use `{source}` for the source name and `{sink}` for the sink name. A flow that
//! crosses a step the analysis assumed is possible, and is reported only when the minimum
//! confidence allows it; by default only proven flows are.

use super::rule_check::RuleCheck;
use super::views::UnitViews;
use crate::domain::flow::taint::{TaintSpec, run};
use crate::domain::rule::RuleMatch;
use ward_analysis_api::domain::ir::{Confidence, SourceUnit, SyntaxNode};

const SOURCE: &str = "{source}";
const SINK: &str = "{sink}";

/// The taint check of one rule.
pub struct TaintCheck {
    spec: TaintSpec,
    message: String,
    minimum: Confidence,
}

impl TaintCheck {
    /// A check over `spec` that reports flows at least as sure as `minimum`.
    #[must_use]
    pub fn new(spec: TaintSpec, message: impl Into<String>, minimum: Confidence) -> Self {
        Self {
            spec,
            message: message.into(),
            minimum,
        }
    }
}

impl RuleCheck for TaintCheck {
    /// Without the graphs of the unit nothing can be found.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        _root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let Some(flow) = &views.flow else {
            return Vec::new();
        };
        let mut found: Vec<RuleMatch> = run(&flow.graphs, &flow.related, &self.spec)
            .into_iter()
            .filter(|finding| finding.confidence() <= self.minimum)
            .map(|finding| RuleMatch {
                span: Some(finding.sink.span),
                message: self
                    .message
                    .replace(SOURCE, &finding.source)
                    .replace(SINK, &finding.sink.name),
                confidence: Some(finding.confidence()),
                assumptions: finding.assumptions,
                path: finding.path,
            })
            .collect();
        found.sort_by_key(|found| found.span.map_or(0, |span| span.start_offset()));
        found
    }
}
