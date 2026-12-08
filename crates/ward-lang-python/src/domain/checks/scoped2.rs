//! More checks over the scopes: unpacked bindings, locals read before assignment and `exit()`.
use super::support::Hit;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{
    Binding, BindingKind, ReferenceAccess, ScopeKind, UnitScopes,
};
use ward_analysis_engine::domain::check::{ScopeView, UnusedBindings, text, visits};

fn by_start(mut hits: Vec<Hit>) -> Vec<Hit> {
    hits.sort_by_key(|hit| hit.span.start_offset());
    hits
}

/// Names a function unpacks and never reads.
pub fn unused_unpacked_binding(_root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    let scopes = view.scopes();
    let found = scopes
        .scopes()
        .iter()
        .filter(|scope| UnusedBindings::is_local_scope(scope) && !scope.open)
        .flat_map(|scope| scope.bindings.iter())
        .filter(|binding| UnusedBindings::is_unused_unpacked(binding, scopes))
        .map(|binding| Hit::with(binding.declaration, binding.name.clone()))
        .collect();
    by_start(found)
}

fn assigned_locally(scopes: &UnitScopes, scope: usize, name: &str) -> bool {
    scopes
        .scopes()
        .iter()
        .filter(|candidate| candidate.id == scope)
        .flat_map(|candidate| candidate.bindings.iter())
        .any(|binding| binding.name == name && binding.kind == BindingKind::Variable)
}

fn in_function(scopes: &UnitScopes, id: usize) -> bool {
    scopes
        .scopes()
        .iter()
        .find(|scope| scope.id == id)
        .is_some_and(|scope| scope.kind == ScopeKind::Function)
}

/// A local read before the function assigns it.
pub fn unbound_local(root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    let scopes = view.scopes_in(&std::collections::BTreeSet::new());
    let bound = branches_bound_by_condition(root);
    scopes
        .references()
        .iter()
        .filter(|reference| {
            reference.before_declaration
                && reference.access == ReferenceAccess::Read
                && in_function(&scopes, reference.scope)
                && assigned_locally(&scopes, reference.scope, &reference.name)
        })
        .filter(|reference| {
            !bound.iter().any(|(name, start, end)| {
                *name == reference.name
                    && *start <= reference.span.start_offset()
                    && reference.span.start_offset() < *end
            })
        })
        .map(|reference| Hit::with(reference.span, reference.name.clone()))
        .collect()
}

/// For each `a if c else b`, the names `c` binds with `:=` and the source range of both
/// branches: the condition runs first, so those names have a value there.
fn branches_bound_by_condition(root: &SyntaxNode) -> Vec<(String, usize, usize)> {
    let mut found = Vec::new();
    for conditional in visits(root, &|kind| kind == "test") {
        let [then, _, condition, _, otherwise] = conditional.node.children.as_slice() else {
            continue;
        };
        for walrus in visits(condition, &|kind| kind == "namedexpr_test") {
            let name = text(&walrus.node.children[0]);
            for branch in [then, otherwise] {
                found.push((name.clone(), branch.span.start_offset(), branch.span.end_offset()));
            }
        }
    }
    found
}

fn imports_exit(bindings: &[Binding]) -> bool {
    bindings.iter().any(|binding| {
        binding.kind == BindingKind::Import
            && (binding.name == "exit" || binding.name == "quit")
            && binding
                .origin
                .as_ref()
                .is_some_and(|origin| origin.specifier == "sys")
    })
}

fn is_exit_call(call: &str) -> bool {
    ["exit(", "quit("]
        .iter()
        .any(|start| call.starts_with(start))
}

/// A call of the site builtin `exit` or `quit` when the file does not import it from `sys`.
pub fn sys_exit_call(root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    if view
        .scopes()
        .scopes()
        .iter()
        .any(|scope| imports_exit(&scope.bindings))
    {
        return Vec::new();
    }
    visits(root, &|kind| kind == "atom_expr")
        .into_iter()
        .filter(|visit| is_exit_call(&text(visit.node)))
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
