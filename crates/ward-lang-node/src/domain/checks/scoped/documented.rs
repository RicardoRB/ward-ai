//! Forms that a rule's definition excepts and that only the scopes of the file show.

use std::collections::BTreeMap;
use super::support::{ReferencesByPlace, ViewedCheck, covers};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingFlag, ReferenceAccess, UnitScopes};
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The findings of another check about a constant, without those about one that is exported or
/// read more than once: its name is then used in several places.
#[derive(Debug, Clone)]
pub struct SingleUseConstantCheck<C>(C);

impl<C> SingleUseConstantCheck<C> {
    /// The check over the findings of `inner`.
    #[must_use]
    pub const fn new(inner: C) -> Self {
        Self(inner)
    }
}

impl<C: RuleCheck> ViewedCheck for SingleUseConstantCheck<C> {
    fn scoped(&self, root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let mut bindings = scopes.bindings();
        bindings.sort_by_key(|binding| binding.declaration.start_offset());
        let mut exports = Vec::new();
        exported(root, &mut exports);
        let mut lists = Vec::new();
        export_lists(root, &mut lists);
        let mut found = self.0.matches(root, unit);
        found.retain(|matched| {
            matched.span.is_none_or(|span| {
                !holds(&exports, &span) && !used_widely(scopes, &bindings, &lists, &span)
            })
        });
        found
    }
}

/// The spans of the declarations that are themselves marked `export`, in source order; what the
/// body of an exported function or class declares is not.
fn exported(node: &SyntaxNode, spans: &mut Vec<Span>) {
    if node.children.iter().any(|token| token.kind == "'export'") || node.kind == "exportStatement" {
        declared(node, spans);
    }
    node.children.iter().for_each(|child| exported(child, spans));
}

/// The spans of the parts of `export` statements that name what is declared elsewhere, in source
/// order.
fn export_lists(node: &SyntaxNode, spans: &mut Vec<Span>) {
    let default_value = node.children.iter().any(|token| token.kind == "'default'")
        && node.children.iter().any(|part| part.kind == "singleExpression");
    if node.kind == "exportModuleItems" || default_value {
        spans.push(node.span);
        return;
    }
    node.children.iter().for_each(|child| export_lists(child, spans));
}

/// The declaration list that an export wraps.
fn declared(node: &SyntaxNode, spans: &mut Vec<Span>) {
    match node.kind.as_str() {
        "variableStatement" | "variableDeclarationList" => spans.push(node.span),
        "sourceElement" | "statement" | "exportStatement" | "exportElement" | "declaration" => {
            node.children.iter().for_each(|child| declared(child, spans));
        }
        _ => {}
    }
}

/// Whether one of the `spans` holds `inner`.
fn holds(spans: &[Span], inner: &Span) -> bool {
    let after = spans.partition_point(|span| span.start_offset() <= inner.start_offset());
    spans[..after].last().is_some_and(|span| covers(span, inner))
}

/// Whether a binding that `statement` declares is exported, also by one of the `lists`, or read
/// more than once; `bindings` are in the order of their declarations.
fn used_widely(scopes: &UnitScopes, bindings: &[&Binding], lists: &[Span], statement: &Span) -> bool {
    let first = bindings.partition_point(|binding| binding.declaration.start_offset() < statement.start_offset());
    bindings[first..]
        .iter()
        .take_while(|binding| binding.declaration.start_offset() <= statement.end_offset())
        .filter(|binding| covers(statement, &binding.declaration))
        .any(|binding| {
            binding.has(BindingFlag::Exported)
                || scopes.uses_of(binding).iter().any(|reference| holds(lists, &reference.span))
                || scopes
                    .uses_of(binding)
                    .iter()
                    .filter(|reference| reference.access != ReferenceAccess::Write)
                    .count()
                    > 1
        })
}

/// The findings of another check about a promise chain started in a callback, without those
/// whose inner callback reads a value of the outer one: a flat chain could not read it.
#[derive(Debug, Clone)]
pub struct FlattenableChainCheck<C>(C);

impl<C> FlattenableChainCheck<C> {
    /// The check over the findings of `inner`.
    #[must_use]
    pub const fn new(inner: C) -> Self {
        Self(inner)
    }
}

impl<C: RuleCheck> ViewedCheck for FlattenableChainCheck<C> {
    fn scoped(&self, root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let references = ReferencesByPlace::new(view.scopes().references());
        let mut chains = BTreeMap::new();
        then_calls(root, &mut chains);
        let mut found = self.0.matches(root, unit);
        found.retain(|matched| {
            let chain = matched.span.and_then(|span| chains.get(&(span.start_offset(), span.end_offset())));
            let Some(chain) = chain else {
                return true;
            };
            let Some(outer) = then_arguments(chain) else {
                return true;
            };
            let mut inner = Vec::new();
            outer.children.iter().for_each(|child| inner_chains(child, &mut inner));
            inner.is_empty() || !inner.into_iter().all(|arguments| reads_from(&references, &outer.span, &arguments.span))
        });
        found
    }
}

/// The calls of `then` by their place.
fn then_calls<'t>(node: &'t SyntaxNode, calls: &mut BTreeMap<(usize, usize), &'t SyntaxNode>) {
    if then_arguments(node).is_some() {
        calls.insert((node.span.start_offset(), node.span.end_offset()), node);
    }
    node.children.iter().for_each(|child| then_calls(child, calls));
}

/// The arguments of a call of `then`.
fn then_arguments(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let [callee, arguments] = node.children.as_slice() else {
        return None;
    };
    let then = callee.children.last().is_some_and(|name| super::support::text(name) == "then");
    (arguments.kind == "arguments" && then).then_some(arguments)
}

fn inner_chains<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    if let Some(arguments) = then_arguments(node) {
        found.push(arguments);
    }
    node.children.iter().for_each(|child| inner_chains(child, found));
}

/// Whether the code at `inner` reads a name declared in `outer` and not in itself.
fn reads_from(references: &ReferencesByPlace<'_>, outer: &Span, inner: &Span) -> bool {
    references
        .inside(inner)
        .filter_map(|reference| reference.resolved.as_ref())
        .any(|binding| covers(outer, &binding.declaration) && !covers(inner, &binding.declaration))
}
