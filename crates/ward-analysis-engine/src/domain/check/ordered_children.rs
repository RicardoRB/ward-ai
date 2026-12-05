//! The checks that compare the children of a node with each other: `duplicate` and `order`.
use super::identifier_pattern::first_descendant;
use super::{NodeFilter, RuleCheck, selects, text};
use crate::domain::rule::RuleMatch;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// Reports, among the children of each node of the filter's kinds, every child of an item kind
/// whose key repeats an earlier child's key. The key is the text of the child's first `key` node,
/// or the child's whole text when no key kind is given; a child without that node is not compared.
pub struct DuplicateCheck {
    filter: NodeFilter,
    items: BTreeSet<String>,
    key: Option<String>,
    message: String,
}

impl DuplicateCheck {
    /// A check over the children of `filter`'s nodes; `{value}` in `message` is the key.
    #[must_use]
    pub fn new(
        filter: NodeFilter,
        items: BTreeSet<String>,
        key: Option<String>,
        message: String,
    ) -> Self {
        Self {
            filter,
            items,
            key,
            message,
        }
    }

    fn key_of(&self, child: &SyntaxNode) -> Option<String> {
        match &self.key {
            None => Some(text(child)),
            Some(kind) => first_descendant(child, kind, &BTreeSet::new()).map(text),
        }
    }

    fn repeats(&self, parent: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let mut seen = BTreeSet::new();
        for child in parent
            .children
            .iter()
            .filter(|c| self.items.contains(&c.kind))
        {
            if let Some(key) = self.key_of(child).filter(|key| !seen.insert(key.clone())) {
                matches.push(RuleMatch::at(child.span, fill(&self.message, &key)));
            }
        }
    }
}

impl RuleCheck for DuplicateCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        for visit in self.filter.select(root, unit.path()) {
            self.repeats(visit.node, &mut matches);
        }
        matches
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.filter.plain_kinds()
    }
}

/// How to read the name of a child: the text of its first node of `name_kind`, not entering the
/// `skip` subtrees.
#[derive(Debug, Clone)]
pub struct GroupBy {
    /// The kind of the name node.
    pub name_kind: String,
    /// The kinds whose subtrees hold no name, such as a return type.
    pub skip: BTreeSet<String>,
}

impl GroupBy {
    fn name_of(&self, child: &SyntaxNode) -> Option<String> {
        first_descendant(child, &self.name_kind, &self.skip).map(text)
    }
}

/// Reports, in each node of the filter's kinds, every child that comes after a child ranked later
/// in `order`, and with a grouping every child whose name was seen before a different one.
pub struct OrderCheck {
    filter: NodeFilter,
    order: Vec<String>,
    group_by: Option<GroupBy>,
    message: String,
}

impl OrderCheck {
    /// A check over the children of `filter`'s nodes. A child ranks by the first entry of `order`
    /// equal to its kind or its text; `{value}` in `message` is the text, or the name, of the child.
    ///
    /// # Errors
    /// Fails when there is neither an order nor a grouping.
    pub fn new(
        filter: NodeFilter,
        order: Vec<String>,
        group_by: Option<GroupBy>,
        message: String,
    ) -> Result<Self, String> {
        if order.is_empty() && group_by.is_none() {
            return Err("an order needs an order list or a group-by".to_owned());
        }
        Ok(Self {
            filter,
            order,
            group_by,
            message,
        })
    }

    fn rank(&self, child: &SyntaxNode) -> Option<usize> {
        let own = text(child);
        self.order
            .iter()
            .position(|entry| *entry == own || selects(entry, child))
    }

    fn misplaced(&self, parent: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let mut highest = None;
        for child in &parent.children {
            let Some(rank) = self.rank(child) else {
                continue;
            };
            if highest.is_some_and(|h| rank < h) {
                matches.push(RuleMatch::at(child.span, fill(&self.message, &text(child))));
            }
            highest = Some(highest.map_or(rank, |h: usize| h.max(rank)));
        }
    }

    fn scattered(&self, parent: &SyntaxNode, group: &GroupBy, matches: &mut Vec<RuleMatch>) {
        let mut seen = BTreeSet::new();
        let mut previous: Option<String> = None;
        for child in &parent.children {
            let takes_part = self.order.is_empty() || self.rank(child).is_some();
            let Some(name) = takes_part.then(|| group.name_of(child)).flatten() else {
                continue;
            };
            if previous.as_ref() != Some(&name) && !seen.insert(name.clone()) {
                matches.push(RuleMatch::at(child.span, fill(&self.message, &name)));
            }
            previous = Some(name);
        }
    }
}

impl RuleCheck for OrderCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        for visit in self.filter.select(root, unit.path()) {
            if !self.order.is_empty() {
                self.misplaced(visit.node, &mut matches);
            }
            if let Some(group) = &self.group_by {
                self.scattered(visit.node, group, &mut matches);
            }
        }
        matches
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.filter.plain_kinds()
    }
}

fn fill(message: &str, value: &str) -> String {
    message.replace("{value}", value).replace("{max}", "")
}
