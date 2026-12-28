//! `require`, `module.exports` and `exports` in TypeScript, where ES import syntax can replace them.
//! A `require` that the file binds, as with `createRequire`, is not CommonJS's; an ambient
//! `declare` of it binds nothing.

use super::support::{ViewedCheck, covers};
use crate::domain::scopes::VERBATIM_COMMONJS;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{BUILTIN_ID, BindingKind, UnitScopes};
use ward_analysis_engine::domain::check::{ForbiddenNodeCheck, RuleCheck, ScopeView};
use ward_analysis_engine::domain::rule::RuleMatch;

const REQUIRE: &str = "require";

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
        let mut found = self.0.matches(root, unit);
        if !found.is_empty() {
            let own = bound_requires(root, view.scopes());
            found.retain(|matched| !matched.span.is_some_and(|span| own.contains(&span.start_offset())));
        }
        found
    }
}

/// Where the file reads a `require` that it declares itself: a call of it starts there.
fn bound_requires(root: &SyntaxNode, scopes: &UnitScopes) -> BTreeSet<usize> {
    scopes
        .references()
        .iter()
        .filter(|reference| {
            reference.resolved.as_ref().is_some_and(|binding| {
                binding.name == REQUIRE && matches!(binding.kind, BindingKind::Import | BindingKind::Constant | BindingKind::Variable | BindingKind::Parameter | BindingKind::Function) && !is_ambient(root, &binding.declaration)
            })
        })
        .map(|reference| reference.span.start_offset())
        .collect()
}

/// Whether `declare` stands on `node` or on a node around the declaration, so nothing exists at
/// run time.
fn is_ambient(node: &SyntaxNode, declaration: &Span) -> bool {
    covers(&node.span, declaration) && (node.children.iter().any(|child| child.kind == "'declare'") || node.children.iter().any(|child| is_ambient(child, declaration)))
}
