//! The scoped checks of unused imports and of names that hide a name of an outer scope.

use super::hidden_field::is_static;
use super::support::{ViewedCheck, fill, holds_offset, nodes_of, sort_by_start};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{
    Binding, BindingFlag, BindingKind, ReferenceAccess, Scope, ScopeKind, UnitScopes,
};
use ward_analysis_engine::domain::check::ScopeView;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The default import the classic JSX transform reads without a written reference.
const JSX_FACTORIES: [&str; 2] = ["React", "h"];

/// Whether the file holds a JSX element, which uses the factory the file imports.
fn has_jsx(root: &SyntaxNode) -> bool {
    ["jsxElement", "jsxSelfClosingElement", "jsxFragment"]
        .iter()
        .any(|kind| !nodes_of(root, kind).is_empty())
}

/// Reports an import whose name nothing in the file reads, like the unused-imports checks of the
/// style tools. A name that the file exports again, a type used in a type position and the
/// factory of a file with JSX are uses.
#[derive(Debug, Clone)]
pub struct UnusedImportsCheck {
    message: String,
}

impl UnusedImportsCheck {
    /// The check; `{value}` in the message is the imported name.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// The identifiers a decorator names, which the scope analysis does not count as reads.
fn decorator_names(root: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for decorator in nodes_of(root, "decorator") {
        collect_names(decorator, &mut names);
    }
    names
}

fn collect_names(node: &SyntaxNode, names: &mut BTreeSet<String>) {
    if node.kind == "Identifier" {
        names.insert(node.fields.get("text").cloned().unwrap_or_default());
    }
    for child in &node.children {
        collect_names(child, names);
    }
}

fn is_unused(scopes: &UnitScopes, binding: &Binding, jsx: bool, decorated: &BTreeSet<String>) -> bool {
    binding.kind == BindingKind::Import
        && !decorated.contains(&binding.name)
        && !binding.has(BindingFlag::Exported)
        && !(jsx && JSX_FACTORIES.contains(&binding.name.as_str()))
        && scopes.uses_of(binding).iter().all(|used| used.access == ReferenceAccess::Write)
}

impl ViewedCheck for UnusedImportsCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let jsx = has_jsx(root);
        let decorated = decorator_names(root);
        let mut found: Vec<RuleMatch> = scopes
            .bindings()
            .into_iter()
            .filter(|binding| is_unused(scopes, binding, jsx, &decorated))
            .map(|binding| RuleMatch::at(binding.declaration, fill(&self.message, &binding.name)))
            .collect();
        sort_by_start(&mut found);
        found
    }
}

/// Reports a name declared inside a function, block or class that an enclosing scope of the file
/// already declares, so the inner name hides the outer one.
#[derive(Debug, Clone)]
pub struct ShadowCheck {
    message: String,
}

impl ShadowCheck {
    /// The check; `{value}` in the message is the name.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// Whether the outer binding is visible where the inner one is declared: a function is hoisted to
/// the start of its scope, any other name from its declaration on.
fn hides(outer: &Binding, inner: &Binding) -> bool {
    outer.name == inner.name
        && outer.kind != BindingKind::Builtin
        && outer.has(BindingFlag::TypeOnly) == inner.has(BindingFlag::TypeOnly)
        && (outer.kind == BindingKind::Function
            || outer.declaration.start_offset() < inner.declaration.start_offset())
}

/// The innermost class element that holds `offset`.
fn element_at(node: &SyntaxNode, offset: usize) -> Option<&SyntaxNode> {
    if !holds_offset(&node.span, offset) {
        return None;
    }
    node.children
        .iter()
        .find_map(|child| element_at(child, offset))
        .or_else(|| (node.kind == "classElement").then_some(node))
}

/// Whether the outer binding is a type parameter of a class that the inner binding, declared in a
/// static member, cannot see: a static member has no access to the type parameters of its class.
fn out_of_static_reach(root: &SyntaxNode, scope: &Scope, outer: &Binding, inner: &Binding) -> bool {
    scope.kind == ScopeKind::Class
        && outer.has(BindingFlag::TypeOnly)
        && element_at(root, inner.declaration.start_offset()).is_some_and(is_static)
}

fn hidden_by(root: &SyntaxNode, scopes: &UnitScopes, scope_id: usize, inner: &Binding) -> bool {
    let mut current = scopes.scopes().get(scope_id).and_then(|scope| scopes.parent(scope));
    while let Some(scope) = current {
        if scope.kind != ScopeKind::Builtin
            && scope.bindings.iter().any(|outer| hides(outer, inner) && !out_of_static_reach(root, scope, outer, inner))
        {
            return true;
        }
        current = scopes.parent(scope);
    }
    false
}

impl ViewedCheck for ShadowCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let mut found: Vec<RuleMatch> = scopes
            .scopes()
            .iter()
            .filter(|scope| !matches!(scope.kind, ScopeKind::Builtin | ScopeKind::Module))
            .flat_map(|scope| scope.bindings.iter().map(move |binding| (scope.id, binding)))
            .filter(|(id, binding)| hidden_by(root, scopes, *id, binding))
            .map(|(_, binding)| RuleMatch::at(binding.declaration, fill(&self.message, &binding.name)))
            .collect();
        sort_by_start(&mut found);
        found
    }
}
