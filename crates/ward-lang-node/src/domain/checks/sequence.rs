//! `node-sibling-sequence`: reports a statement by what comes before or after it in its block.
//!
//! The check reads each container node of the `kinds` it is given. Among the children of one
//! container, comments left out, a child that has one of the `first` shapes is followed, directly
//! when the rule says `adjacent` and anywhere later otherwise, by a child that has one of the
//! `then` shapes. A `$name` capture of the first shape keeps its value in the then shape, so two
//! declarations of the same kind can be told from two of different kinds. The rule reports the
//! later child, or the earlier one with `report = "first"`.

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, RuleCheck, Shape, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// Which child of a matching pair is reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reported {
    /// The child that has a `first` shape.
    First,
    /// The child that has a `then` shape.
    Then,
}

/// The check; see the module documentation.
#[derive(Debug, Clone)]
pub struct SiblingSequenceCheck {
    containers: BTreeSet<String>,
    first: Vec<Shape>,
    then: Vec<Shape>,
    adjacent: bool,
    reported: Reported,
    message: String,
}

impl SiblingSequenceCheck {
    /// The check over the children of the nodes of the `containers` kinds.
    #[must_use]
    pub const fn new(
        containers: BTreeSet<String>,
        first: Vec<Shape>,
        then: Vec<Shape>,
        adjacent: bool,
        reported: Reported,
        message: String,
    ) -> Self {
        Self { containers, first, then, adjacent, reported, message }
    }

    /// The children of `container` that the rule reports, in source order.
    fn pairs<'a>(&self, container: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
        let kids: Vec<&SyntaxNode> = container.children.iter().filter(|c| c.kind != COMMENT_KIND).collect();
        let mut found: Vec<&SyntaxNode> = Vec::new();
        for (at, earlier) in kids.iter().enumerate() {
            let Some(bound) = self.first.iter().find_map(|shape| shape.bindings(earlier)) else {
                continue;
            };
            let after = &kids[at + 1..];
            let after = if self.adjacent { &after[..after.len().min(1)] } else { after };
            for later in after.iter().filter(|later| self.then.iter().any(|shape| shape.matches_with(later, &bound))) {
                let hit = if self.reported == Reported::First { *earlier } else { *later };
                if !found.iter().any(|seen| std::ptr::eq(*seen, hit)) {
                    found.push(hit);
                }
            }
        }
        found.sort_by_key(|node| node.span.start_offset());
        found
    }
}

impl RuleCheck for SiblingSequenceCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| self.containers.contains(kind))
            .into_iter()
            .flat_map(|visit| self.pairs(visit.node))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.containers.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    fn node(kind: &str, children: Vec<SyntaxNode>) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(kind.to_owned(), Span::NOWHERE);
        node.children = children.into();
        node
    }

    fn check(adjacent: bool, reported: Reported) -> SiblingSequenceCheck {
        let shapes = |text: &str| vec![Shape::parse(text).expect("shape")];
        SiblingSequenceCheck::new(BTreeSet::from(["block".to_owned()]), shapes("a"), shapes("b"), adjacent, reported, "m".to_owned())
    }

    fn block(kinds: &[&str]) -> SyntaxNode {
        node("block", kinds.iter().map(|kind| node(kind, Vec::new())).collect())
    }

    fn reported(check: &SiblingSequenceCheck, block: &SyntaxNode) -> Vec<String> {
        check.pairs(block).iter().map(|node| node.kind.to_string()).collect()
    }

    #[test]
    fn a_later_child_is_reported_after_an_earlier_one() {
        assert_eq!(reported(&check(false, Reported::Then), &block(&["a", "c", "b", "b"])), ["b", "b"]);
        assert!(reported(&check(false, Reported::Then), &block(&["b", "a"])).is_empty());
    }

    #[test]
    fn adjacent_asks_for_the_very_next_child_and_skips_comments() {
        assert!(reported(&check(true, Reported::Then), &block(&["a", "c", "b"])).is_empty());
        assert_eq!(reported(&check(true, Reported::Then), &block(&["a", COMMENT_KIND, "b"])), ["b"]);
    }

    #[test]
    fn the_earlier_child_is_reported_once_when_asked() {
        assert_eq!(reported(&check(false, Reported::First), &block(&["a", "b", "b"])), ["a"]);
    }
}
