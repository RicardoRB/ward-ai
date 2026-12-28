//! `require`, `module.exports` and `exports` in TypeScript, where ES import syntax can replace them.

use super::support::ViewedCheck;
use crate::domain::scopes::VERBATIM_COMMONJS;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::BUILTIN_ID;
use ward_analysis_engine::domain::check::{ForbiddenNodeCheck, RuleCheck, ScopeView};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The shapes of the rule, not matched in a file that the compiler takes as CommonJS under
/// `verbatimModuleSyntax`.
pub struct CommonJsCheck(ForbiddenNodeCheck);

impl CommonJsCheck {
    /// The check over the shapes of `shapes`.
    #[must_use]
    pub const fn new(shapes: ForbiddenNodeCheck) -> Self {
        Self(shapes)
    }
}

impl ViewedCheck for CommonJsCheck {
    fn scoped(&self, root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let builtins = view.scopes().scopes().get(BUILTIN_ID);
        if builtins.is_some_and(|scope| scope.bindings.iter().any(|binding| binding.name == VERBATIM_COMMONJS)) {
            return Vec::new();
        }
        self.0.matches(root, unit)
    }
}
