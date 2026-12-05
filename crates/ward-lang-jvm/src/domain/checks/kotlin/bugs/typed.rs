//! The potential-bug checks that read type facts: identity comparisons, map lookups asserted not
//! null, dropped results, casts that cannot succeed and catch clauses an earlier one shadows. A
//! fact the resolver could not give is unknown, and nothing that depends on it is reported.
use super::{ATOMIC, OPERATION, POSTFIX, child, nodes};
use crate::domain::checks::kotlin::support::expression;
use crate::domain::checks::support::{TypedCheck, TypedFind};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{
    FactKind, TypeKind, TypeMembers, TypeRef, TypeShape, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::text;
use ward_analysis_engine::domain::rule::FactNeed;

const COMPARISON: &str = "comparison";
const MAP: &str = "java.util.Map";
const USER_TYPE: &str = "userType";

/// A check that reports `message` at each node of `kind` that `reported` accepts.
fn per_node(
    message: String,
    need: FactNeed,
    kind: &'static str,
    reported: impl Fn(&SyntaxNode, &UnitTypeFacts) -> bool + Send + Sync + 'static,
) -> TypedCheck {
    let find: TypedFind = Box::new(move |root, types| {
        nodes(root, kind)
            .into_iter()
            .filter(|node| reported(node, types))
            .map(|node| node.span)
            .collect()
    });
    TypedCheck::new(message, need, find)
}

/// Reports a Kotlin `===` or `!==` where either operand has one of the `forbidden` types. The
/// forbidden names are JVM names, and `kotlin.String` means `java.lang.String`. An operand whose
/// type is unknown is never reported.
#[must_use]
pub fn referential_equality(forbidden: &BTreeSet<String>, message: String) -> TypedCheck {
    let forbidden: BTreeSet<String> = forbidden.iter().map(|name| jvm_name(name)).collect();
    let need = FactNeed::of(&[COMPARISON], &[FactKind::Type]);
    per_node(
        message,
        need,
        "equalityComparison",
        move |equality, types| is_forbidden_identity(equality, types, &forbidden),
    )
}

fn is_forbidden_identity(
    equality: &SyntaxNode,
    types: &UnitTypeFacts,
    forbidden: &BTreeSet<String>,
) -> bool {
    let [left, operator, right] = equality.children.as_slice() else {
        return false;
    };
    let operand = |node: &SyntaxNode| {
        node.kind == COMPARISON
            && types
                .type_of(&node.span)
                .is_some_and(|ty| ty.array_depth == 0 && forbidden.contains(&ty.name))
    };
    operator.kind == "equalityOperation"
        && matches!(text(operator).as_str(), "===" | "!==")
        && (operand(left) || operand(right))
}

fn jvm_name(name: &str) -> String {
    if name == "kotlin.String" {
        "java.lang.String".to_owned()
    } else {
        name.to_owned()
    }
}

/// Reports a lookup `map[key]!!` or `map.get(key)!!` on a receiver of type `java.util.Map`, or of
/// a type that extends it. A receiver whose type is unknown is never reported.
#[must_use]
pub fn map_get_not_null(message: String) -> TypedCheck {
    let need = FactNeed::of(&[ATOMIC], &[FactKind::Type, FactKind::Shape]);
    per_node(message, need, POSTFIX, is_map_lookup)
}

/// Matches two shapes of the Kotlin tree: `m[k]!!` is flat, with the index and the `!!` as
/// siblings, while `m.get(k)!!` nests the `!!` inside the `.get(...)` call.
fn is_map_lookup(lookup: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let parts = &lookup.children;
    parts.first().is_some_and(|receiver| {
        receiver.kind == ATOMIC
            && is_map(&receiver.span, types)
            && (is_flat_index(parts) || is_nested_get(parts))
    })
}

fn is_flat_index(parts: &[SyntaxNode]) -> bool {
    matches!(parts, [_, access, assertion] if is_index(access) && is_assertion(assertion))
}

fn is_nested_get(parts: &[SyntaxNode]) -> bool {
    let [_, access] = parts else {
        return false;
    };
    if !is_member_access(access) {
        return false;
    }
    let call = &access.children[1].children;
    matches!(call.as_slice(), [receiver, operation, assertion]
        if receiver.kind == ATOMIC
            && text(receiver) == "get"
            && operation.kind == OPERATION
            && text(operation).starts_with('(')
            && is_assertion(assertion))
}

fn is_member_access(access: &SyntaxNode) -> bool {
    matches!(access.children.as_slice(), [operator, rest]
        if access.kind == OPERATION
            && operator.kind == "memberAccessOperator"
            && rest.kind == POSTFIX)
}

fn is_index(access: &SyntaxNode) -> bool {
    let text = text(access);
    access.kind == OPERATION && text.starts_with('[') && text.ends_with(']')
}

fn is_assertion(node: &SyntaxNode) -> bool {
    node.kind == OPERATION && text(node) == "!!"
}

fn is_map(receiver: &Span, types: &UnitTypeFacts) -> bool {
    let named = types
        .type_of(receiver)
        .is_some_and(|ty| ty.array_depth == 0 && ty.name == MAP);
    named
        || types
            .shape_of(receiver)
            .is_some_and(|shape| shape.supertypes.iter().any(|s| s.name == MAP))
}

/// Reports a Kotlin call that is a whole statement, so its result is dropped, when the called
/// method has one of the `return_value` annotations and none of the `ignored` ones. A pattern
/// `*.Name` matches any annotation whose name ends with `.Name`. A call whose target is unknown is
/// never reported.
#[must_use]
pub fn ignored_return_value(
    return_value: BTreeSet<String>,
    ignored: BTreeSet<String>,
    message: String,
) -> TypedCheck {
    let need = FactNeed::of(&[POSTFIX], &[FactKind::Call]);
    let find: TypedFind = Box::new(move |root, types| {
        nodes(root, "statement")
            .into_iter()
            .filter_map(|statement| expression(statement, POSTFIX))
            .filter(|call| {
                types.call_target(&call.span).is_some_and(|target| {
                    any_matches(&return_value, &target.annotations)
                        && !any_matches(&ignored, &target.annotations)
                })
            })
            .map(|call| call.span)
            .collect()
    });
    TypedCheck::new(message, need, find)
}

fn any_matches(patterns: &BTreeSet<String>, names: &[String]) -> bool {
    names.iter().any(|name| {
        patterns
            .iter()
            .any(|pattern| annotation_matches(pattern, name))
    })
}

fn annotation_matches(pattern: &str, name: &str) -> bool {
    pattern
        .strip_prefix('*')
        .map_or(pattern == name, |suffix| name.ends_with(suffix))
}

/// Reports a Kotlin `value as Target` that can never succeed: both the value's class and the
/// target are known classes, neither is a subtype of the other, and at least one of them is final.
/// Subtyping reads all ancestors, not only the direct supertypes. Anything unknown is no finding.
#[must_use]
pub fn unsafe_cast(message: String) -> TypedCheck {
    let need = FactNeed::of(
        &["prefixUnaryExpression"],
        &[FactKind::Type, FactKind::Shape, FactKind::Members],
    );
    per_node(message, need, "typeRHS", is_unsafe_cast)
}

fn is_unsafe_cast(cast: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let [operand, operator, target] = cast.children.as_slice() else {
        return false;
    };
    if operator.kind != "typeOperation" || text(operator) != "as" {
        return false;
    }
    let (Some((source, source_shape)), Some((goal, goal_shape))) =
        (known(&operand.span, types), known(&target.span, types))
    else {
        return false;
    };
    (source_shape.is_final || goal_shape.is_final)
        && !may_be_related(source, &operand.span, goal, &target.span, types)
}

/// The class of the value at `span`, when its type and shape are both known.
fn known<'a>(span: &Span, types: &'a UnitTypeFacts) -> Option<(&'a TypeRef, &'a TypeShape)> {
    let ty = types.type_of(span)?;
    let shape = types.shape_of(span)?;
    is_class(ty, shape).then_some((ty, shape))
}

/// Whether a type is a known class, not an interface, an annotation or an array.
fn is_class(ty: &TypeRef, shape: &TypeShape) -> bool {
    ty.array_depth == 0
        && matches!(
            shape.kind,
            TypeKind::Class | TypeKind::Enum | TypeKind::Record
        )
}

/// Whether one type is, or may be, a subtype of the other. Without the ancestors of both, the
/// answer is that it may be, so the cast is not reported.
fn may_be_related(
    source: &TypeRef,
    from: &Span,
    target: &TypeRef,
    to: &Span,
    types: &UnitTypeFacts,
) -> bool {
    let (Some(source_members), Some(target_members)) =
        (types.members_of(from), types.members_of(to))
    else {
        return true;
    };
    source.name == target.name
        || has_ancestor(source_members, &target.name)
        || has_ancestor(target_members, &source.name)
}

fn has_ancestor(members: &TypeMembers, name: &str) -> bool {
    members
        .ancestors
        .iter()
        .any(|ancestor| ancestor.name == name)
}

/// Reports a `catch` clause whose exception type is the type of an earlier clause of the same
/// `try`, or a subtype of it. Subtyping reads all ancestors of the type. A type whose hierarchy is
/// unknown is never reported as a subtype.
#[must_use]
pub fn unreachable_catch(message: String) -> TypedCheck {
    let need = FactNeed::of(&[USER_TYPE], &[FactKind::Type, FactKind::Members]);
    let find: TypedFind = Box::new(|root, types| {
        nodes(root, "tryExpression")
            .into_iter()
            .flat_map(|try_node| unreachable_clauses(try_node, types))
            .collect()
    });
    TypedCheck::new(message, need, find)
}

/// The spans of the clauses of `try_node` that an earlier clause already catches.
fn unreachable_clauses(try_node: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut earlier: Vec<&SyntaxNode> = Vec::new();
    let mut found = Vec::new();
    for clause in try_node.children.iter().filter(|c| c.kind == "catchBlock") {
        if is_shadowed(clause, &earlier, types) {
            found.push(clause.span);
        }
        earlier.push(clause);
    }
    found
}

fn is_shadowed(clause: &SyntaxNode, earlier: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    let Some(user_type) = child(clause, USER_TYPE) else {
        return false;
    };
    let Some(current) = types.type_of(&user_type.span) else {
        return false;
    };
    let members = types.members_of(&user_type.span);
    earlier
        .iter()
        .filter_map(|prior| caught_name(prior, types))
        .any(|name| name == current.name || members.is_some_and(|m| has_ancestor(m, name)))
}

fn caught_name<'a>(clause: &SyntaxNode, types: &'a UnitTypeFacts) -> Option<&'a str> {
    let user_type = child(clause, USER_TYPE)?;
    types.type_of(&user_type.span).map(|ty| ty.name.as_str())
}
