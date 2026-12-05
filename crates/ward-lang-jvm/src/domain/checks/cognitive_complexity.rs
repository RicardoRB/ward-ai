//! Scores each node of the given kinds with a nesting-aware cognitive complexity. A structure
//! token adds one plus the current nesting, and the children of its node are one level deeper. A
//! flat token adds one wherever it is. An `else if` chain does not nest: its branch keeps the
//! nesting of the chain. The node fails when its score is above the limit.
use super::descendant_count::CountedKinds;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The tokens a score reads.
#[derive(Debug, Clone, Default)]
pub struct CognitiveTokens {
    /// The tokens that nest, such as `if`, with their sibling rules.
    pub structures: CountedKinds,
    /// The tokens that add one wherever they are, such as `&&`.
    pub flat: BTreeSet<String>,
    /// The tokens that continue a chain, such as `else`: they add one, unless the next sibling is
    /// a structure of their own.
    pub chaining: BTreeSet<String>,
}

/// The check: nodes of `kinds` whose cognitive score exceeds `max`.
pub struct CognitiveComplexityCheck {
    /// The node kinds to score.
    pub kinds: BTreeSet<String>,
    /// What counts.
    pub tokens: CognitiveTokens,
    /// The largest allowed score.
    pub max: usize,
    /// The message; `{value}` and `{max}` are filled in.
    pub message: String,
}

impl CognitiveComplexityCheck {
    fn score(&self, node: &SyntaxNode, nesting: usize) -> usize {
        let inner = if self.holds_structure(node) {
            nesting + 1
        } else {
            nesting
        };
        (0..node.children.len())
            .map(|index| self.score_child(node, index, nesting, inner))
            .sum()
    }

    fn score_child(&self, node: &SyntaxNode, index: usize, nesting: usize, inner: usize) -> usize {
        let children = &node.children;
        let child = &children[index];
        if self.tokens.structures.counts(node, child) {
            return 1 + nesting;
        }
        if self.tokens.flat.contains(&child.kind) {
            return 1;
        }
        if self.tokens.chaining.contains(&child.kind) {
            return usize::from(!self.continues_chain(children, index));
        }
        if child.children.is_empty() {
            return 0;
        }
        let deeper = if self.is_chained(children, index) {
            nesting
        } else {
            inner
        };
        self.score(child, deeper)
    }

    /// Whether the token at `index` is followed by a structure of its own.
    fn continues_chain(&self, children: &[SyntaxNode], index: usize) -> bool {
        children
            .get(index + 1)
            .is_some_and(|next| self.holds_structure(next))
    }

    /// Whether the child at `index` is the branch of a chaining token, such as an else if.
    fn is_chained(&self, children: &[SyntaxNode], index: usize) -> bool {
        index > 0
            && self.tokens.chaining.contains(&children[index - 1].kind)
            && self.holds_structure(&children[index])
    }

    fn holds_structure(&self, node: &SyntaxNode) -> bool {
        node.children
            .iter()
            .any(|child| self.tokens.structures.counts(node, child))
    }
}

impl RuleCheck for CognitiveComplexityCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| self.kinds.contains(kind))
            .into_iter()
            .filter_map(|visit| {
                let score = self.score(visit.node, 0);
                (score > self.max).then(|| {
                    let message = self
                        .message
                        .replace("{value}", &score.to_string())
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
