//! The shared check of parameters a function never reads, as `UnusedParameterCheck` finds them.
use super::{RuleCheck, UnitViews};
use crate::domain::rule::RuleMatch;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind, Scope, ScopeKind, UnitScopes};

/// Which function scopes a language checks; the others have a signature it does not control.
pub type FunctionFilter = fn(&Scope, &SourceUnit) -> bool;

/// Reports each parameter of a function that is never read, unless its name starts with `_` or
/// the function sits inside an open class.
pub struct UnusedParameterCheck {
    message: String,
    filter: FunctionFilter,
}

impl UnusedParameterCheck {
    /// A check of the functions `filter` accepts; `{value}` in `message` is the parameter name.
    #[must_use]
    pub fn new(message: String, filter: FunctionFilter) -> Self {
        Self { message, filter }
    }
}

impl RuleCheck for UnusedParameterCheck {
    /// Finds nothing: the check reads the scopes.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(&self, _root: &SyntaxNode, unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        let Some(view) = &views.scopes else {
            return Vec::new();
        };
        let scopes = view.scopes();
        let mut found: Vec<RuleMatch> = scopes
            .scopes()
            .iter()
            .filter(|scope| scope.kind == ScopeKind::Function && !inside_open_class(scope, scopes) && (self.filter)(scope, unit))
            .flat_map(|scope| scope.bindings.iter())
            .filter(|binding| is_unused_parameter(binding, scopes))
            .map(|binding| RuleMatch::at(binding.declaration, self.message.replace("{value}", &binding.name)))
            .collect();
        found.sort_by_key(|found| found.span.map(|span| span.start_offset()));
        found
    }
}

/// Whether `binding` is a parameter, not named `_…`, that nothing reads.
#[must_use]
pub fn is_unused_parameter(binding: &Binding, scopes: &UnitScopes) -> bool {
    binding.kind == BindingKind::Parameter && !binding.name.starts_with('_') && scopes.uses_of(binding).is_empty()
}

fn inside_open_class(scope: &Scope, scopes: &UnitScopes) -> bool {
    let mut ancestor = scopes.parent(scope);
    while let Some(current) = ancestor {
        if current.kind == ScopeKind::Class && current.open {
            return true;
        }
        ancestor = scopes.parent(current);
    }
    false
}
