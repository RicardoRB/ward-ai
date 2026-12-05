//! Reports children out of a given order, or groups of children split apart, as `OrderCheck` does.
use super::{NodeFilter, RuleCheck, first_descendant, selects, text};
use crate::domain::rule::RuleMatch;
use std::collections::{BTreeSet, HashSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// Children of one parent that must stay together, named by their first descendant of a kind.
pub struct GroupBy {
    /// The kind whose text names the group of a child.
    pub name_kind: String,
    /// Kinds whose subtrees the name search does not enter.
    pub skip: BTreeSet<String>,
}

/// The check: `{value}` is the text of the misplaced child or the name of the split group.
pub struct OrderCheck {
    /// Which nodes' children are checked.
    pub filter: NodeFilter,
    /// Texts or selectors, in the order the children must follow; may be empty with a group-by.
    pub order: Vec<String>,
    /// The groups that must not be split, if any.
    pub group_by: Option<GroupBy>,
    /// The message.
    pub message: String,
}

impl OrderCheck {
    fn rank(&self, child: &SyntaxNode) -> Option<usize> {
        let value = text(child);
        self.order.iter().position(|entry| *entry == value || selects(entry, child))
    }

    fn report(&self, child: &SyntaxNode, value: &str) -> RuleMatch {
        RuleMatch::at(child.span, self.message.replace("{value}", value).replace("{max}", ""))
    }

    fn misplaced(&self, parent: &SyntaxNode, found: &mut Vec<RuleMatch>) {
        let mut highest = None;
        for child in &parent.children {
            let Some(rank) = self.rank(child) else {
                continue;
            };
            if highest.is_some_and(|top| rank < top) {
                found.push(self.report(child, &text(child)));
            }
            highest = highest.max(Some(rank));
        }
    }

    fn scattered(&self, parent: &SyntaxNode, group: &GroupBy, found: &mut Vec<RuleMatch>) {
        let mut seen = HashSet::new();
        let mut previous: Option<String> = None;
        for child in &parent.children {
            let takes_part = self.order.is_empty() || self.rank(child).is_some();
            let Some(name) = takes_part.then(|| first_descendant(child, &group.name_kind, &group.skip)).flatten().map(text) else {
                continue;
            };
            if previous.as_deref() != Some(name.as_str()) && !seen.insert(name.clone()) {
                found.push(self.report(child, &name));
            }
            previous = Some(name);
        }
    }
}

impl RuleCheck for OrderCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        for visit in self.filter.select(root, unit.path()) {
            if !self.order.is_empty() {
                self.misplaced(visit.node, &mut found);
            }
            if let Some(group) = &self.group_by {
                self.scattered(visit.node, group, &mut found);
            }
        }
        found
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.filter.plain_kinds()
    }
}
