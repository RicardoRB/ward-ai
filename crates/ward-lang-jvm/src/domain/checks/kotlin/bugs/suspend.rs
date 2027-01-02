//! Reports a `suspend` modifier that a function does not need, and reads the modifiers and names of
//! the Kotlin functions that `suspend` is checked on.
use super::{ATOMIC, OPERATION, POSTFIX, child, nodes};
use crate::domain::checks::finder_checks::{TypedCheck, TypedFind};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const FUNCTION: &str = "functionDeclaration";
const MODIFIER_LIST: &str = "functionModifierList";
const SUSPEND: &str = "suspend";
const PRIVATE: &str = "private";
const CONTINUATION: &str = "kotlin.coroutines.Continuation";
const OVERRIDABLE: [&str; 5] = ["override", "open", "abstract", "actual", "expect"];
const OVERRIDABLE_KINDS: [&str; 3] = ["memberModifier", "inheritanceModifier", "platformModifier"];

/// Reports a `suspend` function whose body has no suspension point: every call in it resolves to
/// a function without a `Continuation` parameter. A body with a call that is unresolved, or that
/// resolves to a suspend function, is never reported, because the call may suspend. Nor is a body
/// that reads the `coroutineContext` property, which only a suspend function can read, or a member
/// that another declaration may override: `override`, `open`, `abstract`, `actual`, `expect`, and
/// a non-private member of an interface, which is open without a keyword.
#[must_use]
pub fn redundant_suspend(message: String) -> TypedCheck {
    let need = FactNeed::of(&[POSTFIX], &[FactKind::Call]);
    let find: TypedFind = Box::new(|root, types| {
        let suspending = suspending_names(root);
        visits(root, &|kind| kind == FUNCTION)
            .iter()
            .filter_map(|visit| redundant(visit, types, &suspending))
            .collect()
    });
    TypedCheck::new(message, need, find)
}

/// The span of the `suspend` modifier of the visited function when its body cannot suspend.
fn redundant(visit: &Visit, types: &UnitTypeFacts, suspending: &BTreeSet<String>) -> Option<Span> {
    let function = visit.node;
    let modifier = suspend_modifier(function)?;
    let body = child(function, "functionBody")?;
    let reported = !is_overridable(function)
        && !is_interface_member(function, &visit.ancestors)
        && !may_suspend(body, types, suspending);
    reported.then_some(modifier.span)
}

fn may_suspend(body: &SyntaxNode, types: &UnitTypeFacts, suspending: &BTreeSet<String>) -> bool {
    reads_coroutine_context(body)
        || nodes(body, POSTFIX)
            .into_iter()
            .filter(|post| is_call(post))
            .any(|call| calls_suspending(call, suspending) || may_be_suspending(call, types))
}

/// Whether the call names a `suspend` function declared in the same unit.
fn calls_suspending(call: &SyntaxNode, suspending: &BTreeSet<String>) -> bool {
    let text = text(call);
    let callee = text.find('(').map_or(text.as_str(), |open| &text[..open]);
    let name_start = callee
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_alphanumeric() || *c == '_')
        .last()
        .map(|(index, _)| index);
    name_start.is_some_and(|start| suspending.contains(&callee[start..]))
}

fn is_call(postfix: &SyntaxNode) -> bool {
    postfix
        .children
        .iter()
        .filter(|c| c.kind == OPERATION)
        .any(|operation| child(operation, "callSuffix").is_some())
}

fn may_be_suspending(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&call.span).is_none_or(|target| {
        target
            .parameters
            .iter()
            .any(|parameter| parameter.name == CONTINUATION)
    })
}

/// The `suspend` modifier written on the function itself, not on one nested in it.
fn suspend_modifier(function: &SyntaxNode) -> Option<&SyntaxNode> {
    let list = child(function, MODIFIER_LIST)?;
    nodes(list, "functionModifier")
        .into_iter()
        .find(|modifier| text(modifier) == SUSPEND)
}

/// Whether another declaration may override, implement or supply the function: its `suspend` is
/// then part of a contract that the body does not decide.
fn is_overridable(function: &SyntaxNode) -> bool {
    child(function, MODIFIER_LIST).is_some_and(|list| {
        visits(list, &|kind| OVERRIDABLE_KINDS.contains(&kind))
            .iter()
            .any(|visit| OVERRIDABLE.contains(&text(visit.node).as_str()))
    })
}

/// Whether the function is a member of an interface, not a local function: such a member is open
/// without the `open` keyword unless it is `private`.
fn is_interface_member(function: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    if is_private(function) {
        return false;
    }
    for index in (1..ancestors.len()).rev() {
        match ancestors[index].kind.as_str() {
            "statements" => return false,
            "classBody" => return is_interface(ancestors[index - 1]),
            _ => {}
        }
    }
    false
}

fn is_interface(declaration: &SyntaxNode) -> bool {
    declaration.kind == "classDeclaration" && child(declaration, "'interface'").is_some()
}

fn is_private(function: &SyntaxNode) -> bool {
    child(function, MODIFIER_LIST).is_some_and(|list| {
        nodes(list, "visibilityModifier")
            .into_iter()
            .any(|modifier| text(modifier) == PRIVATE)
    })
}

/// Whether `body` reads `coroutineContext` without a receiver, the top-level property that only a
/// suspend function can read. `scope.coroutineContext` is a plain member and does not count; a
/// member read of the enclosing scope is not told apart.
fn reads_coroutine_context(body: &SyntaxNode) -> bool {
    visits(body, &|kind| kind == ATOMIC)
        .iter()
        .filter(|visit| text(visit.node) == "coroutineContext")
        .any(|visit| !is_qualified(&visit.ancestors))
}

/// The expression holding the name is the right side of a member access.
fn is_qualified(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.len() >= 2 && ancestors[ancestors.len() - 2].kind == OPERATION
}

/// The names of the functions of the unit that are declared `suspend`.
fn suspending_names(root: &SyntaxNode) -> BTreeSet<String> {
    nodes(root, FUNCTION)
        .into_iter()
        .filter(|function| suspend_modifier(function).is_some())
        .filter_map(|function| child(function, "identifier"))
        .map(text)
        .collect()
}
