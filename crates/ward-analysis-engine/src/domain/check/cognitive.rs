//! Cognitive complexity: each structure adds one plus its nesting, each flat operator one, and a
//! chained structure (`else if`) adds one without nesting deeper.
use super::{CountedKinds, RuleCheck, visits};
use crate::domain::rule::RuleMatch;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// The check: nodes of `kinds` whose score exceeds `max`.
pub struct CognitiveComplexityCheck {
    /// The node kinds to score.
    pub kinds: BTreeSet<String>,
    /// The structures, which add one plus the nesting and nest what they hold.
    pub structures: CountedKinds,
    /// The operators that add one.
    pub flat: BTreeSet<String>,
    /// The tokens that chain the structure after them, such as `else`.
    pub chaining: BTreeSet<String>,
    /// The largest allowed score.
    pub max: usize,
    /// The message; `{value}` and `{max}` are filled in.
    pub message: String,
}

impl CognitiveComplexityCheck {
    fn score(&self, node: &SyntaxNode, nesting: usize) -> usize {
        let inner = if self.holds_structure(node) { nesting + 1 } else { nesting };
        (0..node.children.len()).map(|i| self.score_child(node, i, nesting, inner)).sum()
    }

    fn score_child(&self, node: &SyntaxNode, i: usize, nesting: usize, inner: usize) -> usize {
        let children = &node.children;
        let child = &children[i];
        if self.structures.counts(node, child) {
            return 1 + nesting;
        }
        if self.flat.contains(child.kind.as_str()) {
            return 1;
        }
        if self.chaining.contains(child.kind.as_str()) {
            // An `else` that belongs to no counted structure, as that of a `when` entry, chains nothing.
            return usize::from(self.holds_structure(node) && !self.continues_chain(children, i));
        }
        if child.children.is_empty() {
            return 0;
        }
        self.score(child, if self.is_chained(children, i) { nesting } else { inner })
    }

    fn continues_chain(&self, children: &[SyntaxNode], i: usize) -> bool {
        children.get(i + 1).is_some_and(|next| self.holds_structure(next))
    }

    fn is_chained(&self, children: &[SyntaxNode], i: usize) -> bool {
        i > 0 && self.chaining.contains(children[i - 1].kind.as_str()) && self.holds_structure(&children[i])
    }

    fn holds_structure(&self, node: &SyntaxNode) -> bool {
        node.children.iter().any(|child| self.structures.counts(node, child))
    }
}

impl RuleCheck for CognitiveComplexityCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| self.kinds.contains(kind))
            .into_iter()
            .filter_map(|visit| {
                let score = self.score(visit.node, 0);
                (score > self.max).then(|| {
                    let message = self.message.replace("{value}", &score.to_string()).replace("{max}", &self.max.to_string());
                    RuleMatch::at(visit.node.span, message)
                })
            })
            .collect()
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.kinds.clone()
    }
}
