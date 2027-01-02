//! An `unlock()` on a lock the method, or a method it calls, never acquires.
use crate::domain::checks::jnodes::name;
use crate::domain::checks::jsyntax::name_of;
use crate::domain::checks::finder_checks::{Hit, TypedHitFind, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const METHOD_CALL: &str = "methodCall";
const ACQUIRES: [&str; 3] = ["lock", "lockInterruptibly", "tryLock"];
const QUALIFIED_PARTS: usize = 3;

/// What `unlock-without-lock` reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call])
}

fn is_qualified(node: &SyntaxNode) -> bool {
    node.kind == EXPRESSION
        && node.children.len() == QUALIFIED_PARTS
        && node.children.last().is_some_and(|last| last.kind == METHOD_CALL)
}

fn invoked(call: &SyntaxNode) -> String {
    call.children.last().map(name_of).unwrap_or_default()
}

fn receiver(call: &SyntaxNode) -> String {
    call.children.first().map(text).unwrap_or_default()
}

fn acquires(method: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(method)
        .into_iter()
        .filter(|call| is_qualified(call) && ACQUIRES.contains(&invoked(call).as_str()))
        .map(receiver)
        .collect()
}

fn is_own_call(node: &SyntaxNode) -> bool {
    node.kind == EXPRESSION
        && node.children.last().is_some_and(|last| last.kind == METHOD_CALL)
        && (node.children.len() == 1 || (is_qualified(node) && receiver(node) == "this"))
}

fn is_lock(call: &SyntaxNode, types: &UnitTypeFacts, lock_types: &BTreeSet<String>) -> bool {
    types
        .call_target(&call.span)
        .and_then(|target| target.declaring_type.as_ref())
        .is_some_and(|owner| lock_types.contains(&owner.name))
}

/// A `x.unlock()` of a lock type in a method whose own name has no "lock" and which acquires no
/// `x`, directly or by a method of the file it calls; `{value}` is the receiver.
pub fn unlock_without_lock(lock_types: BTreeSet<String>) -> TypedHitFind {
    Box::new(move |root, types| {
        let methods: Vec<&SyntaxNode> = visits(root, &|kind| kind == "methodDeclaration")
            .into_iter()
            .map(|visit| visit.node)
            .collect();
        let mut by_name: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for method in &methods {
            by_name.entry(name(method)).or_default().extend(acquires(method));
        }
        methods
            .iter()
            .filter(|method| !name(method).to_lowercase().contains("lock"))
            .flat_map(|method| in_method(method, &by_name, types, &lock_types))
            .collect()
    })
}

fn in_method(
    method: &SyntaxNode,
    by_name: &BTreeMap<String, BTreeSet<String>>,
    types: &UnitTypeFacts,
    lock_types: &BTreeSet<String>,
) -> Vec<Hit> {
    let all = all_descendants(method);
    let mut acquired = acquires(method);
    for call in all.iter().filter(|node| is_own_call(node)) {
        acquired.extend(by_name.get(&invoked(call)).into_iter().flatten().cloned());
    }
    all.into_iter()
        .filter(|call| is_qualified(call) && invoked(call) == "unlock")
        .filter(|call| !acquired.contains(&receiver(call)) && is_lock(call, types, lock_types))
        .map(|call| Hit::with(call.span, receiver(call)))
        .collect()
}
