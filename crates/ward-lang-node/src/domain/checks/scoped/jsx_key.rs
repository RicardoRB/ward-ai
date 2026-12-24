//! The missing `key` of an element made in a `map()` callback.

use super::support::ViewedCheck;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{ForbiddenNodeCheck, RuleCheck, ScopeView};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The shapes of the rule, matched only in a file whose JSX builds a virtual DOM: a runtime that
/// creates DOM elements, such as Solid, has no `key`.
pub struct JsxKeyCheck(ForbiddenNodeCheck);

impl JsxKeyCheck {
    /// The check over the shapes of `shapes`.
    #[must_use]
    pub const fn new(shapes: ForbiddenNodeCheck) -> Self {
        Self(shapes)
    }
}

impl ViewedCheck for JsxKeyCheck {
    fn scoped(&self, root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        if view.creates_dom_from_jsx(unit, root) {
            return Vec::new();
        }
        self.0.matches(root, unit)
    }
}
