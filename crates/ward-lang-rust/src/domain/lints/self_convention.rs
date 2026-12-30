//! The receivers that a method name promises, where the shape of the name and receiver alone cannot say: a `to_`
//! method of a `Copy` type takes `self`.
use super::derives::conversions_of_copy_types;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

struct CopyReceivers {
    inner: Box<dyn RuleCheck>,
}

/// The shape check `inner` without its matches on the `to_` methods of the file's `Copy` types.
pub fn without_copy_conversions(inner: Box<dyn RuleCheck>) -> Box<dyn RuleCheck> {
    Box::new(CopyReceivers { inner })
}

impl RuleCheck for CopyReceivers {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let found = self.inner.matches(root, unit);
        if found.is_empty() {
            return found;
        }
        let copies = conversions_of_copy_types(root);
        found
            .into_iter()
            .filter(|one| !copies.iter().any(|copy| Some(copy.span) == one.span))
            .collect()
    }
}
