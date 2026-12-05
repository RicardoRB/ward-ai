//! The checks that every language with scopes shares: undefined names and unused bindings.
use super::{RuleCheck, UnitViews};
use crate::domain::rule::RuleMatch;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{
    Binding, BindingFlag, BindingKind, ReferenceAccess, Scope, ScopeKind, UnitScopes,
};

/// What makes a local binding unused, shared by the checks that report it.
#[derive(Debug, Clone, Copy)]
pub struct UnusedBindings;

impl UnusedBindings {
    /// Whether the bindings of `scope` are local variables of a body.
    #[must_use]
    pub fn is_local_scope(scope: &Scope) -> bool {
        matches!(
            scope.kind,
            ScopeKind::Function | ScopeKind::Block | ScopeKind::Lambda | ScopeKind::Comprehension
        )
    }

    /// Whether `binding` is never read and does not come from destructuring.
    #[must_use]
    pub fn is_unused(binding: &Binding, scopes: &UnitScopes) -> bool {
        Self::is_never_read(binding, scopes) && !binding.has(BindingFlag::Destructured)
    }

    /// Whether `binding` comes from unpacking and is never read.
    #[must_use]
    pub fn is_unused_unpacked(binding: &Binding, scopes: &UnitScopes) -> bool {
        binding.has(BindingFlag::Unpacked) && Self::is_never_read(binding, scopes)
    }

    fn is_never_read(binding: &Binding, scopes: &UnitScopes) -> bool {
        matches!(binding.kind, BindingKind::Variable | BindingKind::Constant)
            && !binding.name.starts_with('_')
            && ![
                BindingFlag::Global,
                BindingFlag::Nonlocal,
                BindingFlag::Exported,
            ]
            .iter()
            .any(|flag| binding.has(*flag))
            && scopes
                .uses_of(binding)
                .iter()
                .all(|usage| usage.access == ReferenceAccess::Write)
    }

    /// The matches of each local binding `selected` accepts, in source order.
    #[must_use]
    pub fn matches(
        scopes: &UnitScopes,
        message: &str,
        selected: fn(&Binding, &UnitScopes) -> bool,
    ) -> Vec<RuleMatch> {
        let mut found: Vec<RuleMatch> = scopes
            .scopes()
            .iter()
            .filter(|scope| Self::is_local_scope(scope) && !scope.open)
            .flat_map(|scope| scope.bindings.iter())
            .filter(|binding| selected(binding, scopes))
            .map(|binding| {
                RuleMatch::at(
                    binding.declaration,
                    message.replace("{value}", &binding.name),
                )
            })
            .collect();
        found.sort_by_key(|found| found.span.map(|span| span.start_offset()));
        found
    }
}

/// Reports each name that no scope declares and that no open scope may supply.
#[derive(Debug, Clone)]
pub struct UndefinedNameCheck {
    message: String,
    environments: BTreeSet<String>,
}

impl UndefinedNameCheck {
    /// The check, with the builtin environments whose names count as declared.
    #[must_use]
    pub const fn new(message: String, environments: BTreeSet<String>) -> Self {
        Self {
            message,
            environments,
        }
    }
}

impl RuleCheck for UndefinedNameCheck {
    /// Finds nothing: the check reads the scopes of the unit.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        _root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let Some(view) = &views.scopes else {
            return Vec::new();
        };
        let scopes = view.scopes_in(&self.environments);
        scopes
            .unresolved()
            .into_iter()
            .filter(|reference| !scopes.is_open(reference))
            .map(|reference| {
                RuleMatch::at(
                    reference.span,
                    self.message.replace("{value}", &reference.name),
                )
            })
            .collect()
    }
}

/// Reports each local variable that nothing reads.
#[derive(Debug, Clone)]
pub struct UnusedBindingCheck {
    message: String,
}

impl UnusedBindingCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for UnusedBindingCheck {
    /// Finds nothing: the check reads the scopes of the unit.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        _root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        views.scopes.as_ref().map_or_else(Vec::new, |view| {
            UnusedBindings::matches(view.scopes(), &self.message, UnusedBindings::is_unused)
        })
    }
}
