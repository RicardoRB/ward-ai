//! The checks that every language with scopes shares: undefined names and unused bindings.
use super::{RuleCheck, UnitViews};
use crate::domain::regex::JavaRegex;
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
            && Self::is_only_written(binding, scopes)
            && scopes
                .scopes()
                .iter()
                .filter(|scope| scope.id == binding.scope)
                .flat_map(|scope| scope.bindings.iter())
                .filter(|other| other.name == binding.name && other.declaration != binding.declaration)
                .all(|other| Self::is_only_written(other, scopes))
                && !Self::read_through_type(binding, scopes)
    }

    /// Whether a type of the same name and scope is read: `const x` and `type x` are one name, and
    /// a use of it, as in `typeof x`, lands on the later declaration.
    fn read_through_type(binding: &Binding, scopes: &UnitScopes) -> bool {
        scopes.scopes()[binding.scope]
            .bindings
            .iter()
            .filter(|other| other.kind == BindingKind::Type && other.name == binding.name)
            .any(|other| {
                scopes
                    .uses_of(other)
                    .iter()
                    .any(|usage| usage.access != ReferenceAccess::Write)
            })
    }

    /// Whether every use of `binding` is a write. A name declared twice in one scope, as `var`
    /// allows, is one variable: a read of either declaration reads both.
    fn is_only_written(binding: &Binding, scopes: &UnitScopes) -> bool {
        scopes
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

/// The spans of the operands of a `typeof` expression, as offsets; a `typeof` type is no expression.
fn type_tested(node: &SyntaxNode, found: &mut BTreeSet<(usize, usize)>) {
    if node.kind == "singleExpression"
        && let [operator, operand] = node.children.as_slice()
        && operator.kind == "'typeof'"
    {
        found.insert((operand.span.start_offset(), operand.span.end_offset()));
    }
    for child in &node.children {
        type_tested(child, found);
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
        root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let Some(view) = &views.scopes else {
            return Vec::new();
        };
        let scopes = view.scopes_in(&self.environments);
        // `typeof name` asks whether the name exists, so it may not be declared
        let mut asked = BTreeSet::new();
        type_tested(root, &mut asked);
        scopes
            .unresolved()
            .into_iter()
            .filter(|reference| !scopes.is_open(reference) && !asked.contains(&(reference.span.start_offset(), reference.span.end_offset())))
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

/// Reports each write of a binding of the given kinds after its declaration, such as an assignment
/// to a constant or to an imported name.
#[derive(Debug, Clone)]
pub struct ReassignedBindingCheck {
    kinds: BTreeSet<BindingKind>,
    message: String,
}

impl ReassignedBindingCheck {
    /// The check of the bindings of `kinds`; `{value}` in `message` is the name.
    #[must_use]
    pub const fn new(kinds: BTreeSet<BindingKind>, message: String) -> Self {
        Self { kinds, message }
    }

    /// The kind named as the Java enum constant names it, such as `CONSTANT`.
    #[must_use]
    pub fn kind_named(name: &str) -> Option<BindingKind> {
        Some(match name {
            "VARIABLE" => BindingKind::Variable,
            "PARAMETER" => BindingKind::Parameter,
            "FUNCTION" => BindingKind::Function,
            "CLASS" => BindingKind::Class,
            "IMPORT" => BindingKind::Import,
            "TYPE" => BindingKind::Type,
            "CONSTANT" => BindingKind::Constant,
            "BUILTIN" => BindingKind::Builtin,
            _ => return None,
        })
    }
}

impl RuleCheck for ReassignedBindingCheck {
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
        let scopes = view.scopes();
        let mut found: Vec<RuleMatch> = scopes
            .bindings()
            .into_iter()
            .filter(|binding| self.kinds.contains(&binding.kind))
            .flat_map(|binding| {
                scopes.uses_of(binding).into_iter().filter(|usage| {
                    usage.access == ReferenceAccess::Write && usage.span != binding.declaration
                })
            })
            .map(|usage| RuleMatch::at(usage.span, self.message.replace("{value}", &usage.name)))
            .collect();
        found.sort_by_key(|found| found.span.map(|span| span.start_offset()));
        found
    }
}

/// Reports each name no scope declares whose text the pattern matches whole.
#[derive(Debug, Clone)]
pub struct UnresolvedNameCheck {
    message: String,
    names: JavaRegex,
}

impl UnresolvedNameCheck {
    /// The check of the unresolved names `names` matches.
    #[must_use]
    pub const fn new(message: String, names: JavaRegex) -> Self {
        Self { message, names }
    }
}

impl RuleCheck for UnresolvedNameCheck {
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
        view.scopes()
            .unresolved()
            .into_iter()
            .filter(|reference| self.names.is_whole_match(&reference.name))
            .map(|reference| RuleMatch::at(reference.span, self.message.clone()))
            .collect()
    }
}
