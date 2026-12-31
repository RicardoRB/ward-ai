//! The checks of a built-in name: a name that the file declares itself is another binding.

use super::support::{ReferencesByPlace, ViewedCheck};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingFlag, BindingKind};
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The findings of another check, without those whose first name, the one the finding is about,
/// resolves to a value that the file declares. A type of that name hides no value.
#[derive(Debug, Clone)]
pub struct BuiltInNameCheck<C>(C);

impl<C> BuiltInNameCheck<C> {
    /// The check over the findings of `inner`.
    #[must_use]
    pub const fn new(inner: C) -> Self {
        Self(inner)
    }
}

impl<C: RuleCheck> ViewedCheck for BuiltInNameCheck<C> {
    fn scoped(&self, root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let references = ReferencesByPlace::new(view.scopes().references());
        let mut found = self.0.matches(root, unit);
        found.retain(|matched| {
            let Some(span) = matched.span else { return true };
            references
                .inside(&span)
                .next()
                .and_then(|reference| reference.resolved.as_ref())
                .is_none_or(|binding| binding.kind == BindingKind::Type || binding.has(BindingFlag::TypeOnly))
        });
        found
    }
}
