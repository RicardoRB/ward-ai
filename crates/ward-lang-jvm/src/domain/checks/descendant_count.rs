//! Counts the descendants of each node of the given kinds, adds a base, and reports a total above
//! the limit.
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The kinds a count adds up; a kind counts only when its parent passes the sibling rules.
#[derive(Debug, Clone, Default)]
pub struct CountedKinds {
    /// The kinds to count.
    pub kinds: BTreeSet<String>,
    /// The sibling kind each counted kind needs, by kind.
    pub requires_sibling: BTreeMap<String, String>,
    /// The sibling kind that cancels each counted kind, by kind.
    pub cancelled_by: BTreeMap<String, String>,
}

impl CountedKinds {
    pub(crate) fn counts(&self, parent: &SyntaxNode, child: &SyntaxNode) -> bool {
        let has = |kind: &String| parent.children.iter().any(|c| &c.kind == kind);
        self.kinds.contains(&child.kind)
            && self.requires_sibling.get(&child.kind).is_none_or(has)
            && !self.cancelled_by.get(&child.kind).is_some_and(has)
    }
}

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
