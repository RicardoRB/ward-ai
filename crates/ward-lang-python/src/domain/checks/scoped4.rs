//! Redefined functions, variables a `locals()` call may read, and variables used far from where
//! they are declared.
use super::helpers::of_kinds;
use super::scope_names::FileNames;
use super::helpers::decorator_names;
use super::support::Hit;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{
    Binding, BindingKind, Scope, ScopeKind, UnitScopes,
};
use ward_analysis_engine::domain::check::{ScopeView, UnusedBindings, text, visits};

fn by_start(mut hits: Vec<Hit>) -> Vec<Hit> {
    hits.sort_by_key(|hit| hit.span.start_offset());
    hits
}

fn holds(node: &SyntaxNode, offset: usize) -> bool {
    node.span.start_offset() <= offset && offset < node.span.end_offset()
}

// ---- function-redefined ----

type Definition<'t> = (&'t SyntaxNode, Vec<&'t SyntaxNode>);

fn find<'t>(
    node: &'t SyntaxNode,
    offset: usize,
    ancestors: &mut Vec<&'t SyntaxNode>,
) -> Option<Definition<'t>> {
    if let Some(child) = node.children.iter().find(|child| holds(child, offset)) {
        ancestors.push(node);
        let inside = find(child, offset, ancestors);
        ancestors.pop();
        if inside.is_some() {
            return inside;
        }
    }
    let is_definition = node.kind == "funcdef" || node.kind == "classdef";
    (is_definition && holds(node, offset)).then(|| (node, ancestors.clone()))
}

fn definition_at<'t>(root: &'t SyntaxNode, binding: &Binding) -> Option<Definition<'t>> {
    find(root, binding.declaration.start_offset(), &mut Vec::new())
}

fn decorated_exempt(decorated: &SyntaxNode, name: &str) -> bool {
    decorated
        .children
        .iter()
        .filter(|child| child.kind != "funcdef" && child.kind != "classdef")
        .map(text)
        .any(|source| source.starts_with(&format!("@{name}.")) || source.contains("overload"))
}

/// Whether the definition with these ancestors has a decorator, seen past `async`.
fn is_decorated(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.iter().rev().take(2).any(|ancestor| ancestor.kind == "decorated")
}

/// A decorated `_` names what nothing refers to by name, such as each handler that a decorator
/// registers.
fn exempt(ancestors: &[&SyntaxNode], name: &str) -> bool {
    (name == "_" && is_decorated(ancestors)) || ancestors.iter().any(|ancestor| {
        matches!(
            ancestor.kind.as_str(),
            "if_stmt" | "try_stmt" | "while_stmt" | "for_stmt" | "with_stmt"
        ) || (ancestor.kind == "decorated" && decorated_exempt(ancestor, name))
    })
}

fn overload_stub(definition: Option<&Definition<'_>>) -> bool {
    definition.is_some_and(|(_, ancestors)| {
        ancestors
            .iter()
            .filter(|ancestor| ancestor.kind == "decorated")
            .flat_map(|ancestor| decorator_names(ancestor))
            .any(|name| name.ends_with("overload"))
    })
}

fn is_function_or_class(binding: &Binding) -> bool {
    matches!(binding.kind, BindingKind::Function | BindingKind::Class)
}

/// A function or class that replaces an earlier one of the same name.
pub fn function_redefined(root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    let mut found = Vec::new();
    for scope in view.scopes().scopes() {
        for (index, current) in scope.bindings.iter().enumerate() {
            if !is_function_or_class(current) {
                continue;
            }
            let earlier = scope.bindings[..index]
                .iter()
                .rfind(|b| is_function_or_class(b) && b.name == current.name);
            let Some(earlier) = earlier else {
                continue;
            };
            if overload_stub(definition_at(root, earlier).as_ref()) {
                continue;
            }
            let reported = definition_at(root, current)
                .filter(|(_, ancestors)| !exempt(ancestors, &current.name));
            if let Some((node, _)) = reported {
                found.push(Hit::with(node.span, current.name.clone()));
            }
        }
    }
    by_start(found)
}

// ---- possibly-unused-variable ----

fn locals_calls(root: &SyntaxNode) -> Vec<Span> {
    visits(root, &|kind| kind == "atom_expr")
        .iter()
        .filter(|visit| text(visit.node).starts_with("locals()"))
        .map(|visit| visit.node.span)
        .collect()
}

fn region_holds(region: &Span, call: &Span) -> bool {
    region.start_offset() <= call.start_offset() && call.start_offset() < region.end_offset()
}

fn innermost(scopes: &UnitScopes, call: &Span) -> Option<usize> {
    scopes
        .scopes()
        .iter()
        .filter(|candidate| region_holds(&candidate.span, call))
        .max_by_key(|candidate| (candidate.span.start_offset(), candidate.id))
        .map(|candidate| candidate.id)
}

/// A local that nothing reads by name, in a function whose `locals()` call may read it.
pub fn possibly_unused_variable(root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    let scopes = view.scopes();
    let calls = locals_calls(root);
    let mut found = Vec::new();
    for scope in scopes.scopes() {
        if UnusedBindings::is_local_scope(scope) && scope.open {
            let owned: Vec<&Span> = calls
                .iter()
                .filter(|call| innermost(scopes, call) == Some(scope.id))
                .collect();
            found.extend(
                scope
                    .bindings
                    .iter()
                    .filter(|binding| UnusedBindings::is_unused(binding, scopes))
                    .filter(|binding| {
                        owned
                            .iter()
                            .any(|call| call.start_line() > binding.declaration.start_line())
                    })
                    .map(|binding| Hit::with(binding.declaration, binding.name.clone())),
            );
        }
    }
    by_start(found)
}

// ---- python-variable-distance ----

fn items(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if matches!(
            child.kind.as_str(),
            "statements" | "statements_impl" | "stmt" | "statementList"
        ) {
            found.extend(items(child));
        } else {
            found.push(child);
        }
    }
    found
}

fn index_holding(items: &[&SyntaxNode], span: &Span) -> Option<usize> {
    items
        .iter()
        .position(|item| holds(item, span.start_offset()))
}

fn distance(root: &SyntaxNode, declaration: &Span, usage: &Span) -> Option<usize> {
    let mut node = root;
    loop {
        let siblings = items(node);
        let from = index_holding(&siblings, declaration)?;
        let to = index_holding(&siblings, usage)?;
        if from != to {
            return (to > from).then(|| to - from - 1);
        }
        node = siblings[from];
    }
}

fn first_use(binding: &Binding, scopes: &UnitScopes) -> Option<Span> {
    scopes
        .uses_of(binding)
        .iter()
        // A later assignment is a use too: it replaces the value the declaration gave.
        .filter(|usage| usage.span.start_offset() > binding.declaration.start_offset())
        .map(|usage| usage.span)
        .min_by_key(Span::start_offset)
}

fn is_local(scope: &Scope) -> bool {
    matches!(scope.kind, ScopeKind::Function | ScopeKind::Block)
}

/// Where the targets that are annotated `Final` start: a constant may be declared far from its use.
fn finals(root: &SyntaxNode) -> Vec<usize> {
    let file = FileNames::new(root);
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter_map(|statement| {
            let [target, annotated] = statement.node.children.as_slice() else { return None };
            let annotation = annotated.children.get(1).filter(|_| annotated.kind == "annassign").map(text)?;
            let head = annotation.split('[').next().unwrap_or_default();
            let meant = file.imported_as(&statement.ancestors, head.trim())?;
            matches!(meant.as_str(), "typing.Final" | "typing_extensions.Final").then(|| target.span.start_offset())
        })
        .collect()
}

/// A variable first read more than `max` statements after the one that declares it.
pub fn variable_distance(max: usize) -> super::support::ScopedBoxed {
    Box::new(move |root, view| {
        let scopes = view.scopes();
        let fixed = finals(root);
        let found = scopes
            .scopes()
            .iter()
            .filter(|scope| is_local(scope))
            .flat_map(|scope| scope.bindings.iter())
            .filter(|binding| binding.kind == BindingKind::Variable)
            .filter(|binding| !fixed.contains(&binding.declaration.start_offset()))
            .filter(|binding| {
                first_use(binding, scopes)
                    .and_then(|usage| distance(root, &binding.declaration, &usage))
                    .is_some_and(|far| far > max)
            })
            .map(|binding| Hit::with(binding.declaration, binding.name.clone()))
            .collect();
        by_start(found)
    })
}
