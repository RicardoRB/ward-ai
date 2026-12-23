//! A check whose rules each report one pattern of an analysis that finds the patterns of all of
//! them, so the file is analysed once and its rules share the result.
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews};
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// One of the patterns that an analysis of a file finds together.
pub trait UnitPattern: Copy + PartialEq + Send + Sync + 'static {
    /// The type facts the analysis reads.
    fn needs() -> FactNeed;

    /// Every pattern found in `root`, the tree of `unit`, with where it is.
    fn found_in(root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts, views: &UnitViews) -> Vec<(Self, Span)>;
}

/// What the analysis found in a file, kept for the rules of its other patterns.
struct Findings<P>(Vec<(P, Span)>);

/// The check: the findings of one pattern.
pub struct UnitPatternCheck<P> {
    pattern: P,
    message: String,
}

impl<P> UnitPatternCheck<P> {
    /// A check of `pattern` with the message of the rule.
    #[must_use]
    pub const fn new(pattern: P, message: String) -> Self {
        Self { pattern, message }
    }
}

impl<P: UnitPattern> RuleCheck for UnitPatternCheck<P> {
    /// Finds nothing: without the type facts the check has nothing to read.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        P::needs()
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.matches_typed_viewed(root, unit, types, &UnitViews::default())
    }

    fn matches_typed_viewed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts, views: &UnitViews) -> Vec<RuleMatch> {
        let findings = views.work.once(|| Findings(P::found_in(root, unit, types, views)));
        let own = findings.0.iter().filter(|(pattern, _)| *pattern == self.pattern);
        own.map(|(_, at)| RuleMatch::at(*at, self.message.clone())).collect()
    }
}
