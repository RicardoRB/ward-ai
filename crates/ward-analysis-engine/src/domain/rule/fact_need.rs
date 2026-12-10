//! What a rule reads from the type facts.

use std::collections::BTreeSet;
use ward_analysis_api::domain::types::FactKind;

/// The syntax node kinds a rule asks about and the kinds of fact it asks for each; the engine asks
/// the facts of a unit once for them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FactNeed {
    /// The kinds of syntax node whose spans the rule queries.
    pub node_kinds: BTreeSet<String>,
    /// The kinds of fact it reads.
    pub facts: BTreeSet<FactKind>,
}

impl FactNeed {
    /// The need of a rule that reads no type facts.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// A need of `node_kinds` and `facts`.
    #[must_use]
    pub fn of(node_kinds: &[&str], facts: &[FactKind]) -> Self {
        Self {
            node_kinds: node_kinds.iter().map(|kind| (*kind).to_owned()).collect(),
            facts: facts.iter().copied().collect(),
        }
    }

    /// Whether nothing is read.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.facts.is_empty()
    }
}
