//! The check of top-level `let` bindings that a function assigns.

use super::support::{ViewedCheck, fill};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{
    BindingFlag, BindingKind, ReferenceAccess, ScopeKind, UnitScopes,
};
use ward_analysis_engine::domain::check::ScopeView;
use ward_analysis_engine::domain::rule::RuleMatch;

/// Reports a module-level `let` that the body of a function assigns: state that outlives a call
/// and that every caller shares. A `let` assigned only at the top level is fine.
#[derive(Debug, Clone)]
pub struct ModuleStateCheck {
    message: String,
}

impl ModuleStateCheck {
    /// The check; `{value}` in the message is the name.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// Whether the scope `id` is, or lies inside, a function.
fn inside_function(scopes: &UnitScopes, id: usize) -> bool {
    let mut current = scopes.scopes().get(id);
    while let Some(scope) = current {
        if matches!(scope.kind, ScopeKind::Function | ScopeKind::Lambda) {
            return true;
        }
        current = scopes.parent(scope);
    }
    false
}

impl ViewedCheck for ModuleStateCheck {
    fn scoped(&self, _root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        scopes
            .module()
            .bindings
            .iter()
            .filter(|binding| {
                binding.kind == BindingKind::Variable
                    && binding.has(BindingFlag::Lexical)
                    && !binding.has(BindingFlag::Const)
            })
            .filter(|binding| {
                scopes.uses_of(binding).iter().any(|use_| {
                    use_.access == ReferenceAccess::Write && inside_function(scopes, use_.scope)
                })
            })
            .map(|binding| RuleMatch::at(binding.declaration, fill(&self.message, &binding.name)))
            .collect()
    }
}
