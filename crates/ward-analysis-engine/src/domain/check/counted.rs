//! The kinds a count adds up, with the sibling rules that keep or cancel each one.
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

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
    /// Whether `child` of `parent` is counted.
    #[must_use]
    pub fn counts(&self, parent: &SyntaxNode, child: &SyntaxNode) -> bool {
        let has = |kind: &String| parent.children.iter().any(|c| &c.kind == kind);
        self.kinds.contains(&child.kind)
            && self.requires_sibling.get(&child.kind).is_none_or(has)
            && !self.cancelled_by.get(&child.kind).is_some_and(has)
    }
}
