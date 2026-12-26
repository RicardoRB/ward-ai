//! What the declarations of a file say about the values a hook reads: which bindings never change
//! between renders (the results of `useRef` and `useEffectEvent`, the setters of `useState`,
//! `useReducer` and `useTransition`, a `useCallback` whose inputs are all stable), which are `const`
//! bindings of a literal, and where each binding is initialised.

use super::tree::{Call, dotted_name};
use crate::domain::project::imports::imported_names;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{ScopeKind, UnitScopes};
use ward_analysis_engine::domain::check::{first_leaf, leaves, text, visits};

const REACT: &str = "react";
const SETTER_HOOKS: [&str; 3] = ["useState", "useReducer", "useTransition"];
const REF_HOOKS: [&str; 2] = ["useRef", "useEffectEvent"];
const CALLBACK_HOOK: &str = "useCallback";

/// How the file calls the hooks of React.
pub(super) struct Imports {
    pub(super) named: BTreeSet<String>,
    pub(super) namespaces: BTreeSet<String>,
}

pub(super) fn react_imports(root: &SyntaxNode) -> Imports {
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
pub(super) fn hook_of<'a>(call: &'a Call<'_>, imports: &Imports) -> Option<&'a str> {
    hook_named(&call.callee, imports)
}

/// The export of React a callee written as `name` or `React.name` is, when the file imports it from
/// React.
pub(super) fn hook_named<'a>(callee: &'a str, imports: &Imports) -> Option<&'a str> {
    match callee.split_once('.') {
        Some((namespace, member)) if imports.namespaces.contains(namespace) => Some(member),
        Some(_) => None,
        None if imports.named.contains(callee) => Some(callee),
        None => None,
    }
}

/// A `useState` or `useReducer` declaration: the offsets of the bindings of its value and setter.
pub(super) struct StatePair {
    pub(super) value: Option<usize>,
    pub(super) setter: usize,
}

/// The `[value, setter] = useState(...)` and `useReducer(...)` declarations of the file.
pub(super) fn state_pairs(root: &SyntaxNode, imports: &Imports) -> Vec<StatePair> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "variableDeclaration") {
        let node = visit.node;
        let Some(equals) = node.children.iter().position(|child| child.kind == "'='") else { continue };
        let Some(init) = node.children.get(equals + 1) else { continue };
        if !matches!(init_hook(unwrapped(init), imports).as_deref(), Some("useState" | "useReducer")) {
            continue;
        }
        let pattern: Vec<&SyntaxNode> = node.children[..equals].iter().filter(|child| child.kind != "typeAnnotation").collect();
        let slots = slot_offsets(&pattern);
        if let Some(setter) = slots.get(1).copied().flatten() {
            found.push(StatePair { value: slots.first().copied().flatten(), setter });
        }
    }
    found
}

/// What the declaration of a binding makes of it.
#[derive(Default)]
pub(super) struct Declared {
    /// Declaration offsets of the bindings that never change between renders.
    pub(super) stable: BTreeSet<usize>,
    /// Declaration offsets of the stable `useCallback` bindings. A list may name one its hook reads.
    pub(super) callbacks: BTreeSet<usize>,
    /// Declaration offsets of the `const` bindings of a literal.
    pub(super) literal: BTreeSet<usize>,
    /// Declaration offset of each binding of a declaration with an initializer, with the span of
    /// that initializer.
    pub(super) initializers: BTreeMap<usize, Span>,
}

/// A `useCallback` declaration: the binding it makes and what its dependency array lists.
struct CallbackDeclaration<'t> {
    binding: usize,
    dependencies: Vec<&'t SyntaxNode>,
}

pub(super) fn declared(root: &SyntaxNode, imports: &Imports, scopes: &UnitScopes) -> Declared {
    let mut found = Declared::default();
    let mut callbacks = Vec::new();
    for visit in visits(root, &|kind| kind == "variableDeclaration") {
        let node = visit.node;
        let Some(equals) = node.children.iter().position(|child| child.kind == "'='") else { continue };
        let Some(init) = node.children.get(equals + 1) else { continue };
        let pattern: Vec<&SyntaxNode> = node.children[..equals].iter().filter(|child| child.kind != "typeAnnotation").collect();
        let slots = slot_offsets(&pattern);
        for offset in slots.iter().flatten() {
            found.initializers.insert(*offset, init.span);
        }
        let call = unwrapped(init);
        match init_hook(call, imports).as_deref() {
            Some(name) if SETTER_HOOKS.contains(&name) => found.stable.extend(slots.get(1).copied().flatten()),
            Some(name) if REF_HOOKS.contains(&name) => found.stable.extend(slots.first().copied().flatten()),
            Some(CALLBACK_HOOK) => callbacks.extend(callback_declaration(call, &slots)),
            _ => {}
        }
        let constant = visit.ancestors.iter().rev().take(2).any(|ancestor| {
            ancestor.children.iter().any(|child| child.kind == "varModifier" && text(child) == "const")
        });
        if constant && init.children.first().is_some_and(|first| first.kind == "literal") {
            found.literal.extend(slots.first().copied().flatten());
        }
    }
    settle_callbacks(&callbacks, scopes, &mut found);
    found
}

/// A `useCallback` whose dependency array lists only stable values is as stable as they are; a
/// callback that lists another stable callback makes the next round find it, so this repeats until
/// nothing new is stable.
fn settle_callbacks(callbacks: &[CallbackDeclaration<'_>], scopes: &UnitScopes, found: &mut Declared) {
    loop {
        let before = found.stable.len();
        for callback in callbacks {
            if !found.stable.contains(&callback.binding) && callback.dependencies.iter().all(|entry| holds_still(entry, scopes, found)) {
                found.stable.insert(callback.binding);
                found.callbacks.insert(callback.binding);
            }
        }
        if found.stable.len() == before {
            return;
        }
    }
}

/// Whether the entry of a dependency array names something that never changes between renders:
/// a name of the module or of no scope, a stable binding, or a `const` literal.
fn holds_still(entry: &SyntaxNode, scopes: &UnitScopes, found: &Declared) -> bool {
    let Some(leaf) = first_leaf(entry) else { return false };
    if dotted_name(entry).is_none_or(|name| name.contains('.')) {
        return false;
    }
    let Some(binding) = scopes.references().iter().find(|r| r.span == leaf.span).and_then(|r| r.resolved.as_ref()) else {
        return true;
    };
    let offset = binding.declaration.start_offset();
    matches!(scopes.scopes()[binding.scope].kind, ScopeKind::Module | ScopeKind::Builtin)
        || found.stable.contains(&offset)
        || found.literal.contains(&offset)
}

fn callback_declaration<'t>(call: &'t SyntaxNode, slots: &[Option<usize>]) -> Option<CallbackDeclaration<'t>> {
    let binding = slots.first().copied().flatten()?;
    let arguments = call.children.iter().find(|child| child.kind == "arguments")?;
    // the TypeScript tree wraps the arguments in a list, the JavaScript tree does not
    let listed = arguments.children.iter().flat_map(|child| match child.kind.as_str() {
        "argumentList" => child.children.iter().collect::<Vec<_>>(),
        _ => vec![child],
    });
    let array = listed.filter(|argument| argument.kind == "argument").nth(1)?;
    let expression = array.children.iter().find(|child| child.kind == "singleExpression")?;
    let literal = expression.children.iter().find(|child| child.kind == "arrayLiteral")?;
    let dependencies = visits(literal, &|kind| kind == "arrayElement").into_iter().map(|visit| visit.node.children.first()).collect::<Option<Vec<_>>>()?;
    Some(CallbackDeclaration { binding, dependencies })
}

/// The expression under `as` and `satisfies`: `useRef(null) as Ref` is a `useRef`.
fn unwrapped(init: &SyntaxNode) -> &SyntaxNode {
    let mut current = init;
    while let [inner, operator, ..] = current.children.as_slice()
        && matches!(operator.kind.as_str(), "'as'" | "'satisfies'")
    {
        current = inner;
    }
    current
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

/// The declaration offset of the name each slot of a declaration pattern binds: the one slot of a
/// plain name, the slots of an array pattern (`[, set]` leaves the first empty).
fn slot_offsets(pattern: &[&SyntaxNode]) -> Vec<Option<usize>> {
    let array = pattern
        .iter()
        .find_map(|part| if part.kind == "arrayLiteral" { Some(*part) } else { part.children.iter().find(|child| child.kind == "arrayLiteral") });
    let Some(array) = array else {
        let first = pattern.iter().flat_map(|part| leaves(part)).find(|leaf| leaf.kind == "Identifier");
        return vec![first.map(|leaf| leaf.span.start_offset())];
    };
    let mut slots = vec![None];
    let Some(list) = array.children.iter().find(|child| child.kind == "elementList") else { return slots };
    for child in &list.children {
        match child.kind.as_str() {
            "','" => slots.push(None),
            "arrayElement" => {
                let name = leaves(child).into_iter().find(|leaf| leaf.kind == "Identifier");
                if let Some(slot) = slots.last_mut() {
                    *slot = name.map(|leaf| leaf.span.start_offset());
                }
            }
            _ => {}
        }
    }
    slots
}
