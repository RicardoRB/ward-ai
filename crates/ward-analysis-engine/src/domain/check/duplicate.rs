//! Reports children of a node whose key repeats an earlier child's key.
use super::identifier_pattern::first_descendant;
use super::{NodeFilter, RuleCheck, text};
use crate::domain::rule::RuleMatch;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// Reports, among the children of each node of the filter's kinds, every child of an item kind
/// whose key repeats an earlier child's key. The key is the text of the child's first `key` node,
/// or the child's whole text when no key kind is given; a child without that node is not compared.
/// The search does not enter a nested node of the parents' kinds, whose items belong to another
/// parent. A child that holds a node of one of the accessor kinds (a getter or a setter) does not
/// repeat an earlier child of the same key that holds a node of another accessor kind: the two
/// define one property. The searches for the key and the accessors do not enter the `opaque` kinds
/// either: an object's key is never inside one of its values.
pub struct DuplicateCheck {
    filter: NodeFilter,
    items: BTreeSet<String>,
    key: Option<String>,
    accessors: BTreeSet<String>,
    message: String,
    /// The parents' kinds and the `opaque` kinds, which the searches below an item do not enter.
    skip: BTreeSet<String>,
}

impl DuplicateCheck {
    /// A check over the children of `filter`'s nodes; `{value}` in `message` is the key. The key
    /// and accessor searches do not enter the `opaque` kinds.
    #[must_use]
    pub fn new(
        filter: NodeFilter,
        items: BTreeSet<String>,
        key: Option<String>,
        (accessors, opaque): (BTreeSet<String>, BTreeSet<String>),
        message: String,
    ) -> Self {
        let skip = filter.kinds().iter().cloned().chain(opaque).collect();
        Self {
            filter,
            items,
            key,
            accessors,
            message,
            skip,
        }
    }

    /// The accessor kind that `child` holds, or an empty text for a plain item.
    fn role(&self, child: &SyntaxNode) -> String {
        self.accessors
            .iter()
            .find(|kind| first_descendant(child, kind, &self.skip).is_some())
            .cloned()
            .unwrap_or_default()
    }

    fn key_of(&self, child: &SyntaxNode) -> Option<String> {
        match &self.key {
            None => Some(text(child)),
            Some(kind) => first_descendant(child, kind, &self.skip).map(text),
        }
    }

    fn repeats(&self, parent: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let mut seen: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for child in parent
            .children
            .iter()
            .filter(|c| self.items.contains(c.kind.as_str()))
        {
            let Some(key) = self.key_of(child) else {
                continue;
            };
            let role = self.role(child);
            let roles = seen.entry(key.clone()).or_default();
            let conflict = !roles.is_empty()
                && (role.is_empty() || roles.contains(&role) || roles.contains(""));
            roles.insert(role);
            if conflict {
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
