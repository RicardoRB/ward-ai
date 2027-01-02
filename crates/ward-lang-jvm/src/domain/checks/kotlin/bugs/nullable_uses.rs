//! The checks of what a name with known nullness is used for: a cast to a non-null type, a
//! `toString()` of a nullable value, and a `requireNotNull` of a value that
//! cannot be null. A name whose nullness is unknown, such as one smart-cast by an earlier check, is
//! never reported.
use super::class_guard::has_own_class;
use super::{ATOMIC, OPERATION, POSTFIX, nodes};
use crate::domain::checks::kotlin::source_tokens::expression;
use crate::domain::checks::finder_checks::{TypedCheck, TypedFind};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, Nullness, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const TYPE_RHS: &str = "typeRHS";
const SIMPLE_IDENTIFIER: &str = "simpleIdentifier";
const TO_STRING: &str = ".toString()";
const GUARDS: [&str; 2] = ["requireNotNull", "checkNotNull"];

fn need() -> FactNeed {
    FactNeed::of(&[ATOMIC], &[FactKind::Annotations])
}

/// The atomic expression of a lone name below `node`, when `node` is nothing but that name.
fn bare_name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    expression(node, ATOMIC).filter(|atomic| matches!(atomic.children.as_slice(), [name] if name.kind == SIMPLE_IDENTIFIER))
}

fn nullness_of(node: &SyntaxNode, types: &UnitTypeFacts) -> Nullness {
    bare_name(node).map_or(Nullness::Unknown, |name| types.nullness(&name.span))
}

fn check(message: String, find: impl Fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span> + Send + Sync + 'static) -> TypedCheck {
    let find: TypedFind = Box::new(find);
    TypedCheck::new(message, need(), find)
}

/// Whether the cast is of a name that may be null and that no guard by class has ruled out.
fn casts_nullable(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let [operand, operator, target] = visit.node.children.as_slice() else {
        return false;
    };
    text(operator) == "as"
        && !text(target).ends_with('?')
        && nullness_of(operand, types) == Nullness::Nullable
        && !bare_name(operand).is_some_and(|name| has_own_class(&visit.ancestors, visit.node, &text(name)))
}

/// Reports `name as Type` where `name` may be null and `Type` is not nullable.
#[must_use]
pub fn cast_nullable_to_non_nullable(message: String) -> TypedCheck {
    check(message, |root, types| {
        visits(root, &|kind| kind == TYPE_RHS)
            .into_iter()
            .filter(|visit| casts_nullable(visit, types))
            .map(|visit| visit.node.span)
            .collect()
    })
}

/// Reports `name.toString()` where `name` may be null, which gives the text `null`. A string
/// template is not read: the type facts do not type the expressions inside one.
#[must_use]
pub fn nullable_to_string(message: String) -> TypedCheck {
    check(message, |root, types| {
        let calls = nodes(root, POSTFIX).into_iter().filter(|call| match call.children.as_slice() {
            [receiver, operation] => {
                operation.kind == OPERATION && text(operation).starts_with(TO_STRING) && nullness_of(receiver, types) == Nullness::Nullable
            }
            _ => false,
        });
        calls.map(|node| node.span).collect()
    })
}

/// Reports `requireNotNull(name)` and `checkNotNull(name)` where `name` is not null.
#[must_use]
pub fn unnecessary_not_null_check(message: String) -> TypedCheck {
    check(message, |root, types| {
        nodes(root, POSTFIX)
            .into_iter()
            .filter(|call| guarded_argument(call).is_some_and(|argument| nullness_of(argument, types) == Nullness::NonNull))
            .map(|call| call.span)
            .collect()
    })
}

/// The lone argument of a `requireNotNull(...)` or `checkNotNull(...)` call.
fn guarded_argument(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let [callee, operation] = call.children.as_slice() else { return None };
    if !GUARDS.contains(&text(callee).as_str()) {
        return None;
    }
    let [suffix] = operation.children.as_slice() else { return None };
    let [arguments] = suffix.children.as_slice() else { return None };
    match arguments.children.as_slice() {
        [_, argument, _] if argument.kind == "valueArgument" => Some(argument),
        _ => None,
    }
}
