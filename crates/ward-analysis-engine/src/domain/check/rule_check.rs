//! One check of a declarative rule.
use crate::domain::rule::{ProjectMatch, RuleMatch};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// One check of a declarative rule, run over the syntax tree of a source unit.
pub trait RuleCheck: Send + Sync {
    /// The places in `root`, the tree of `unit`, where the check fails, in source order.
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch>;

    /// The node kinds the check reads; none by default.
    fn node_kinds(&self) -> BTreeSet<String> {
        BTreeSet::new()
    }
}

/// A check that is a fact about several files, run once after the per-unit rules.
pub trait ProjectCheck: Send + Sync {
    /// The matches over the trees of every file of the rule's languages, by path.
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch>;
}
