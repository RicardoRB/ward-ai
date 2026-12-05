//! A check built around a finder: it reports the rule's message at each span the finder returns.
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// Finds the places of one check in a tree.
pub type Find = fn(&SyntaxNode) -> Vec<Span>;

/// A check that reports its message at each span its finder returns.
pub struct FindCheck {
    message: String,
    find: Find,
}

impl FindCheck {
    /// A check with the message of the rule and its finder.
    #[must_use]
    pub const fn new(message: String, find: Find) -> Self {
        Self { message, find }
    }
}

impl RuleCheck for FindCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.find)(root)
            .into_iter()
            .map(|span| RuleMatch::at(span, self.message.clone()))
            .collect()
    }
}
