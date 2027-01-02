//! Counts the descendants of each node of the given kinds, adds a base, and reports a total above
//! the limit.
use crate::domain::checks::kotlin::source_tokens::has_no_modifier;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
pub use ward_analysis_engine::domain::check::CountedKinds;
use ward_analysis_engine::domain::check::{RuleCheck, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The check: nodes of `kinds` whose `base` plus counted descendants exceed `max`.
pub struct DescendantCountCheck {
    /// The node kinds to measure.
    pub kinds: BTreeSet<String>,
    /// What is counted.
    pub counted: CountedKinds,
    /// Added to the count.
    pub base: usize,
    /// The largest allowed total.
    pub max: usize,
    /// Modifier keywords that exempt the declaration around a measured node: the signature of an
    /// `actual` or `external` function is fixed by its `expect` declaration or by the host.
    pub exempt_modifiers: BTreeSet<String>,
    /// The message; `{value}` and `{max}` are filled in.
    pub message: String,
}

impl DescendantCountCheck {
    fn count(&self, node: &SyntaxNode) -> usize {
        node.children
            .iter()
            .map(|child| usize::from(self.counted.counts(node, child)) + self.count(child))
            .sum()
    }
}

impl RuleCheck for DescendantCountCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| self.kinds.contains(kind))
            .into_iter()
            .filter(|visit| {
                let words: Vec<&str> = self.exempt_modifiers.iter().map(String::as_str).collect();
                words.is_empty() || visit.parent().is_none_or(|parent| has_no_modifier(parent, &words))
            })
            .filter_map(|visit| {
                let total = self.base + self.count(visit.node);
                (total > self.max).then(|| {
                    let message = self
                        .message
                        .replace("{value}", &total.to_string())
                        .replace("{max}", &self.max.to_string());
                    RuleMatch::at(visit.node.span, message)
                })
            })
            .collect()
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.kinds.clone()
    }
}
