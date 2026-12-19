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
//! and `const` bindings of a literal never need listing.
//!
//! shortcut: a dependency counts as covering a value when its first name is that value (`props.a`
//! covers `props`), and no missing value is reported when the array holds an entry that is not a
//! plain name or dotted name; upgrade by comparing the member paths the callback reads.

use super::tree::{Call, calls, dotted_name, function_of};
use crate::domain::checks::scoped::support::{ViewedCheck, covers, fill, sort_by_start};
use crate::domain::project::imports::imported_names;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingKind, ScopeKind};
use ward_analysis_engine::domain::check::{ScopeView, first_leaf, leaf_text, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const REACT: &str = "react";
const HOOKS: [&str; 5] = ["useEffect", "useLayoutEffect", "useInsertionEffect", "useCallback", "useMemo"];
const IMPERATIVE: &str = "useImperativeHandle";
const SETTER_HOOKS: [&str; 3] = ["useState", "useReducer", "useTransition"];
const REF_HOOKS: [&str; 2] = ["useRef", "useEffectEvent"];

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

/// How the file calls the hooks of React.
struct Imports {
    named: BTreeSet<String>,
    namespaces: BTreeSet<String>,
}

fn react_imports(root: &SyntaxNode) -> Imports {
    let mut found = Imports { named: BTreeSet::new(), namespaces: BTreeSet::new() };
    for import in imported_names(root).into_iter().filter(|import| import.specifier == REACT) {
        match import.member.as_str() {
            "*" | "default" => {
                found.namespaces.insert(import.local);
            }
            member if member == import.local => {
                found.named.insert(import.local);
            }
            _ => {}
        }
    }
    found
}

/// The hook a call is, when it names one of the hooks of React.
fn hook_of<'a>(call: &'a Call<'_>, imports: &Imports) -> Option<&'a str> {
    let hook = match call.callee.split_once('.') {
        Some((namespace, member)) if imports.namespaces.contains(namespace) => member,
        Some(_) => return None,
        None if imports.named.contains(&call.callee) => call.callee.as_str(),
        None => return None,
    };
    (HOOKS.contains(&hook) || hook == IMPERATIVE).then_some(hook)
}

/// What the declaration of a binding makes of it.
#[derive(Default)]
struct Declared {
    /// Declaration offsets of the bindings that never change between renders.
    stable: BTreeSet<usize>,
    /// Declaration offsets of the `const` bindings of a literal.
    literal: BTreeSet<usize>,
}

fn declared(root: &SyntaxNode, imports: &Imports) -> Declared {
    let mut found = Declared::default();
    for visit in visits(root, &|kind| kind == "variableDeclaration") {
        let node = visit.node;
        let Some(equals) = node.children.iter().position(|child| child.kind == "'='") else { continue };
        let Some(init) = node.children.get(equals + 1) else { continue };
        let pattern: Vec<&SyntaxNode> = node.children[..equals].iter().filter(|child| child.kind != "typeAnnotation").collect();
        let leaves: Vec<usize> = pattern
            .iter()
            .flat_map(|part| ward_analysis_engine::domain::check::leaves(part))
            .filter(|leaf| leaf.kind == "Identifier")
            .map(|leaf| leaf.span.start_offset())
            .collect();
        let hook = init_hook(init, imports);
        match hook.as_deref() {
            Some(name) if SETTER_HOOKS.contains(&name) => found.stable.extend(leaves.get(1)),
            Some(name) if REF_HOOKS.contains(&name) => found.stable.extend(leaves.first()),
            _ => {}
        }
        let constant = visit.ancestors.iter().rev().take(2).any(|ancestor| {
            ancestor.children.iter().any(|child| child.kind == "varModifier" && text(child) == "const")
        });
        if constant && init.children.first().is_some_and(|first| first.kind == "literal") {
            found.literal.extend(leaves.first());
        }
    }
    found
}

fn init_hook(init: &SyntaxNode, imports: &Imports) -> Option<String> {
    let callee = dotted_name(init.children.first()?)?;
    let name = match callee.split_once('.') {
        Some((namespace, member)) if imports.namespaces.contains(namespace) => member.to_owned(),
        None => callee,
        Some(_) => return None,
    };
    Some(name)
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
        let facts = declared(root, &imports);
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
            let scope = &scopes.scopes()[binding.scope];
            let local = !matches!(scope.kind, ScopeKind::Module | ScopeKind::Builtin)
                && matches!(binding.kind, BindingKind::Variable | BindingKind::Constant | BindingKind::Parameter | BindingKind::Function | BindingKind::Class);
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
                .map(|binding| facts.stable.contains(&binding.declaration.start_offset()));
            if (stable == Some(true) || (stable == Some(false) && !read.contains(name.as_str())))
                && let Some(leaf) = first_leaf(expression)
            {
                found.push(RuleMatch::at(leaf.span, fill(&self.unnecessary, name)));
            }
        }
        found
    }
}
