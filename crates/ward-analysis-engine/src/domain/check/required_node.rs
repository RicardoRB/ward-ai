//! Reports each selected node that lacks what a requirement asks for.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, SyntaxNode};
use super::{NodeFilter, RuleCheck, Visit};
use crate::domain::rule::RuleMatch;

/// What a node must have; every non-empty part must hold.
#[derive(Debug, Clone, Default)]
pub struct Requirement {
    /// Kinds of which a direct child must exist.
    pub child: BTreeSet<String>,
    /// Kinds of which a descendant must exist.
    pub descendant: BTreeSet<String>,
    /// Kinds whose subtrees the descendant search does not enter.
    pub skip: BTreeSet<String>,
    /// Kinds of which a sibling must exist.
    pub sibling: BTreeSet<String>,
    /// Kind paths (`a>b`) of body nodes that, when empty, exempt the node from the other parts.
    pub empty_body: BTreeSet<String>,
    /// Kinds of which a direct child exempts the node from every other part.
    pub exempt_child: BTreeSet<String>,
}

impl Requirement {
    fn met(&self, visit: &Visit) -> bool {
        let node = visit.node;
        node.children.iter().any(|c| self.exempt_child.contains(c.kind.as_str()))
            || self.has_empty_body(node)
            || (self.child_met(node) && self.descendant_met(node) && self.sibling_met(visit))
    }

    fn has_empty_body(&self, node: &SyntaxNode) -> bool {
        node.children.iter().any(|c| {
            self.is_empty_body_at(c) || (!self.skip.contains(c.kind.as_str()) && self.has_empty_body(c))
        })
    }

    fn is_empty_body_at(&self, node: &SyntaxNode) -> bool {
        self.empty_body.iter().any(|path| {
            let steps: Vec<&str> = path.split('>').collect();
            follows_empty_path(node, &steps)
        })
    }

    fn child_met(&self, node: &SyntaxNode) -> bool {
        self.child.is_empty() || node.children.iter().any(|c| self.child.contains(c.kind.as_str()))
    }

    fn descendant_met(&self, node: &SyntaxNode) -> bool {
        self.descendant.is_empty() || self.has_descendant(node)
    }

    fn has_descendant(&self, node: &SyntaxNode) -> bool {
        node.children.iter().any(|c| {
            self.descendant.contains(c.kind.as_str())
                || (!self.skip.contains(c.kind.as_str()) && self.has_descendant(c))
        })
    }

    fn sibling_met(&self, visit: &Visit) -> bool {
        self.sibling.is_empty()
            || visit.parent().is_some_and(|parent| {
                parent
                    .children
                    .iter()
                    .any(|c| !std::ptr::eq(c, visit.node) && self.sibling.contains(c.kind.as_str()))
            })
    }
}

/// A body is empty when only punctuation tokens, written as `'x'` kinds, remain in it.
fn is_empty(body: &SyntaxNode) -> bool {
    body.children.iter().all(|c| c.kind.starts_with('\''))
}

fn follows_empty_path(node: &SyntaxNode, steps: &[&str]) -> bool {
    match steps.split_first() {
        Some((first, rest)) if node.kind == *first => {
            if rest.is_empty() {
                is_empty(node)
            } else {
                node.children.iter().any(|c| follows_empty_path(c, rest))
            }
        }
        _ => false,
    }
}

/// The check.
pub struct RequiredNodeCheck {
    /// Which nodes are measured.
    pub filter: NodeFilter,
    /// What they must have.
    pub requirement: Requirement,
    /// The message.
    pub message: String,
    /// How sure a finding is: low when the rule needs facts the syntax tree does not hold.
    pub certainty: Certainty,
}

impl RuleCheck for RequiredNodeCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        self.filter
            .select(root, unit.path())
            .into_iter()
            .filter(|visit| !self.requirement.met(visit))
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()).with_certainty(self.certainty))
            .collect()
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.filter.plain_kinds()
    }
}
