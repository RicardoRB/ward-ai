//! Reports children of a node whose key repeats an earlier child's key.
use super::identifier_pattern::first_descendant;
use super::{NodeFilter, RuleCheck, text};
use crate::domain::rule::RuleMatch;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// Reports, among the children of each node of the filter's kinds, every child of an item kind
/// whose key repeats an earlier child's key. The key is the text of the child's first `key` node,
/// or the child's whole text when no key kind is given; a child without that node is not compared.
/// The search does not enter a nested node of the parents' kinds, whose items belong to another
/// parent.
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
            Some(kind) => first_descendant(child, kind, self.filter.kinds()).map(text),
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

fn fill(message: &str, value: &str) -> String {
    message.replace("{value}", value).replace("{max}", "")
}
