//! The Kotlin checks that read the scopes of a unit, as detekt's unused-declaration, var-could-be-val,
//! nested-class visibility and name-shadowing rules do. Each check finds bindings; the finding is
//! at the binding's declaration, with `{value}` in the message standing for its name.

mod locals;
mod mentions;
mod source;
mod unused;

pub use mentions::Mentions;
pub use source::{Source, has_word};

use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, UnitScopes};
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews};
use ward_analysis_engine::domain::rule::RuleMatch;

/// Finds the bindings a scope check reports, given the scopes and the text of the unit.
pub type FindBindings = for<'a> fn(&'a UnitScopes, &Source, &Mentions) -> Vec<&'a Binding>;

/// What a scope check reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeRule {
    /// A parameter that the body never reads.
    UnusedParameter,
    /// A private function that the file never mentions.
    UnusedPrivateMember,
    /// A private class that the file never mentions.
    UnusedPrivateClass,
    /// A private property that the file never mentions again.
    UnusedPrivateProperty,
    /// A `var` that is never assigned after its declaration.
    VarCouldBeVal,
    /// A public nested class of an internal top-level class.
    NestedClassesVisibility,
    /// A local whose name an enclosing block or lambda already binds.
    NameShadowing,
}

impl ScopeRule {
    fn find(self) -> FindBindings {
        match self {
            Self::UnusedParameter => unused::parameters,
            Self::UnusedPrivateMember => unused::private_members,
            Self::UnusedPrivateClass => unused::private_classes,
            Self::UnusedPrivateProperty => unused::private_properties,
            Self::VarCouldBeVal => locals::var_could_be_val,
            Self::NestedClassesVisibility => locals::nested_classes_visibility,
            Self::NameShadowing => locals::name_shadowing,
        }
    }

    /// The member check reports in the order of the scopes, as detekt does; the others in
    /// source order.
    fn sorted(self) -> bool {
        self != Self::UnusedPrivateMember
    }
}

/// A check that reports the bindings its rule finds in the scopes of a unit.
pub struct ScopeCheck {
    rule: ScopeRule,
    message: String,
}

impl ScopeCheck {
    /// The check of `rule`; `{value}` in `message` stands for the name.
    #[must_use]
    pub fn new(rule: ScopeRule, message: String) -> Self {
        Self { rule, message }
    }
}

impl RuleCheck for ScopeCheck {
    /// Finds nothing: the check reads the scopes of the unit.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let Some(view) = views.scopes.as_ref() else {
            return Vec::new();
        };
        let source = Source::new(unit.text());
        let mut found: Vec<RuleMatch> = (self.rule.find())(view.scopes(), &source, &Mentions::of(root))
            .into_iter()
            .map(|binding| {
                RuleMatch::at(
                    binding.declaration,
                    self.message.replace("{value}", &binding.name),
                )
            })
            .collect();
        if self.rule.sorted() {
            found.sort_by_key(|m| m.span.map_or(0, |span| span.start_offset()));
        }
        found
    }
}
