//! Reports a React hook whose dependency array does not match what its callback reads, as Biome
//! reports it: a value of the component that the callback reads and the array leaves out, a listed
//! value the callback never reads or that never changes (a state setter, a ref), and a dependency
//! argument that is not an array literal.
//!
//! The hooks are `useEffect`, `useLayoutEffect`, `useInsertionEffect`, `useCallback`, `useMemo` and
//! `useImperativeHandle` imported from `react` (by name, or as a member of its default or namespace
//! import). A hook call without a second argument is not reported. The values that count are the
//! parameters and locals of the functions around the call; imports, module-level names, the results
//! of `useRef`, `useEffectEvent` and the setters of `useState`, `useReducer` and `useTransition`,
//! and `const` bindings of a literal never need listing; neither does a `useCallback` whose own
//! dependency array lists only such values. A listed value built from values the callback reads (a
//! memo key) is not reported as unnecessary, nor is a stable `useCallback` that the hook reads.
//!
//! shortcut: a dependency counts as covering a value when its first name is that value (`props.a`
//! covers `props`), and no missing value is reported when the array holds an entry that is not a
//! plain name or dotted name; upgrade by comparing the member paths the callback reads.

use super::stability::{Declared, Imports, declared, hook_of as react_hook, react_imports};
use super::tree::{Call, calls, dotted_name, function_of};
use crate::domain::checks::scoped::support::{ViewedCheck, covers, fill, sort_by_start};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind, ScopeKind, UnitScopes};
use ward_analysis_engine::domain::check::{ScopeView, first_leaf, leaf_text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const HOOKS: [&str; 5] = ["useEffect", "useLayoutEffect", "useInsertionEffect", "useCallback", "useMemo"];
const IMPERATIVE: &str = "useImperativeHandle";

/// The check; the messages carry `{value}`, the name of the dependency.
#[derive(Debug, Clone)]
pub struct ExhaustiveDependenciesCheck {
    missing: String,
    unnecessary: String,
    not_array: String,
}

impl ExhaustiveDependenciesCheck {
    /// The check with the messages of a missing dependency, an unnecessary one, and a dependency
    /// argument that is not an array literal.
    #[must_use]
    pub const fn new(missing: String, unnecessary: String, not_array: String) -> Self {
        Self { missing, unnecessary, not_array }
    }
}

/// The hook a call is, when it names one of the hooks this check reads.
fn hook_of<'a>(call: &'a Call<'_>, imports: &Imports) -> Option<&'a str> {
    react_hook(call, imports).filter(|hook| HOOKS.contains(hook) || *hook == IMPERATIVE)
}

/// The dependencies an array literal lists: the name of each entry, or none when an entry is not a
/// plain or dotted name.
fn listed(array: &SyntaxNode) -> Option<Vec<(String, &SyntaxNode)>> {
    let mut entries = Vec::new();
    for element in visits(array, &|kind| kind == "arrayElement").into_iter().map(|visit| visit.node) {
        let expression = element.children.first()?;
        entries.push((dotted_name(expression)?, expression));
    }
    Some(entries)
}

impl ViewedCheck for ExhaustiveDependenciesCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let imports = react_imports(root);
        if imports.named.is_empty() && imports.namespaces.is_empty() {
            return Vec::new();
        }
        let facts = declared(root, &imports, view.scopes());
        let mut found = Vec::new();
        for call in calls(root) {
            let Some(hook) = hook_of(&call, &imports) else { continue };
            let (closure, dependencies) = if hook == IMPERATIVE { (1, 2) } else { (0, 1) };
            let (Some(callback), Some(array)) = (call.arguments.get(closure).and_then(|a| function_of(a)), call.arguments.get(dependencies))
            else {
                continue;
            };
            found.extend(self.check_call(&call, callback, array, view, &facts));
        }
        sort_by_start(&mut found);
        found
    }
}

impl ExhaustiveDependenciesCheck {
    fn check_call(&self, call: &Call<'_>, callback: &SyntaxNode, array: &SyntaxNode, view: &ScopeView, facts: &Declared) -> Vec<RuleMatch> {
        let Some(literal) = visits(array, &|kind| kind == "arrayLiteral").into_iter().next().map(|visit| visit.node).filter(|_| first_leaf(array).is_some_and(|leaf| leaf_text(leaf) == "["))
        else {
            return vec![RuleMatch::at(first_leaf(array).map_or(call.callee_span, |leaf| leaf.span), self.not_array.clone())];
        };
        let Some(entries) = listed(literal) else { return Vec::new() };
        let scopes = view.scopes();
        let inside = |span: &Span| covers(&callback.span, span);
        let mut captured: BTreeMap<String, Span> = BTreeMap::new();
        let mut read: BTreeSet<&str> = BTreeSet::new();
        for reference in scopes.references().iter().filter(|r| inside(&r.span)) {
            read.insert(reference.name.as_str());
            let Some(binding) = &reference.resolved else { continue };
            let local = is_local(binding, scopes);
            let offset = binding.declaration.start_offset();
            if local && !inside(&binding.declaration) && !facts.stable.contains(&offset) && !facts.literal.contains(&offset) {
                captured.entry(reference.name.clone()).or_insert(reference.span);
            }
        }
        let roots: BTreeSet<&str> = entries.iter().map(|(name, _)| name.split('.').next().unwrap_or(name)).collect();
        let mut found: Vec<RuleMatch> = captured
            .iter()
            .filter(|(name, _)| !roots.contains(name.as_str()))
            .map(|(name, span)| RuleMatch::at(*span, fill(&self.missing, name)))
            .collect();
        for (name, expression) in &entries {
            if name.contains('.') {
                continue;
            }
            let stable = scopes
                .references()
                .iter()
                .find(|r| first_leaf(expression).is_some_and(|leaf| leaf.span == r.span))
                .and_then(|r| r.resolved.as_ref())
                .filter(|binding| !matches!(scopes.scopes()[binding.scope].kind, ScopeKind::Module | ScopeKind::Builtin))
                .map(|binding| binding.declaration.start_offset());
            // React's own lint asks for a callback to be listed, so naming one the hook reads is fine.
            let listed_callback = read.contains(name.as_str()) && stable.is_some_and(|offset| facts.callbacks.contains(&offset));
            let stable = stable.map(|offset| facts.stable.contains(&offset));
            let unread = stable == Some(false) && !read.contains(name.as_str()) && !derived_from_reads(expression, scopes, facts, &read);
            if (stable == Some(true) && !listed_callback || unread)
                && let Some(leaf) = first_leaf(expression)
            {
                found.push(RuleMatch::at(leaf.span, fill(&self.unnecessary, name)));
            }
        }
        found
    }
}

/// Whether a binding is a value of the component: declared in a scope below the module, as a
/// variable, constant, parameter, function or class.
fn is_local(binding: &Binding, scopes: &UnitScopes) -> bool {
    !matches!(scopes.scopes()[binding.scope].kind, ScopeKind::Module | ScopeKind::Builtin)
        && matches!(binding.kind, BindingKind::Variable | BindingKind::Constant | BindingKind::Parameter | BindingKind::Function | BindingKind::Class)
}

/// Whether a listed dependency is a value built from names the callback reads (a key made with
/// `const key = a + b`, or with a `useMemo` over `a` and `b`, while the callback reads `a` and `b`):
/// such a key changes when they do, so it is not called unnecessary, while the values it is built
/// from are still reported when the array leaves them out.
fn derived_from_reads(expression: &SyntaxNode, scopes: &UnitScopes, facts: &Declared, read: &BTreeSet<&str>) -> bool {
    let Some(leaf) = first_leaf(expression) else { return false };
    let Some(binding) = scopes.references().iter().find(|r| r.span == leaf.span).and_then(|r| r.resolved.as_ref()) else { return false };
    let Some(init) = facts.initializers.get(&binding.declaration.start_offset()) else { return false };
    scopes.references().iter().filter(|r| covers(init, &r.span)).any(|r| {
        r.name != binding.name && read.contains(r.name.as_str()) && r.resolved.as_ref().is_some_and(|source| is_local(source, scopes))
    })
}
