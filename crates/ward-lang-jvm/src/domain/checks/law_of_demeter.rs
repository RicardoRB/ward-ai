//! A call on a value that another call returned, as PMD's law of Demeter does with its default
//! trust radius of 1: `value.get().use()` reaches one call too far through a value of a type
//! outside the class. The value and the call's result must have a type whose class is read, so an
//! unknown one reports nothing: whether the result is one the rule trusts (`Optional`, a stream, a
//! collection by its supertypes) depends on it. A call is trusted, and not reported, when
//!
//! - it returns the type of its receiver (a builder),
//! - the receiver's type or the type the call returns is in `java.` or `javax.`, or is a
//!   collection, map, iterator or reactive stream by its supertypes,
//! - the receiver is a record,
//! - the call is a getter without arguments, or returns only fields and objects it made,
//! - the object is made for the caller: the result of a static method, or of `build()`,
//! - the receiver is an element of a collection the class holds in a field, or a local that holds
//!   an object the method made,
//! - the receiver's type matches a trusted pattern.
use super::call_match::call_arguments;
use super::demeter_friends;
use super::jnodes::{name, simple_name};
use super::support::{Hit, TypedHitFind};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, TypeKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const METHOD_CALL: &str = "methodCall";
const CLASS: &str = "classDeclaration";
const CHAIN_PARTS: usize = 3;
const PLATFORM_PREFIXES: [&str; 2] = ["java.", "javax."];
/// Types that carry values rather than being a friend's part: containers, and the reactive streams
/// that stand beside `java.util.stream` and `java.util.concurrent.Flow`.
const CONTAINERS: [&str; 4] = ["java.util.Collection", "java.util.Map", "java.util.Iterator", "org.reactivestreams.Publisher"];
const BUILD: &str = "build";

/// What the check reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Type, FactKind::Shape, FactKind::Call, FactKind::Members],
    )
}

/// The finder of a law-of-demeter check; `trusted` holds the patterns that the whole qualified
/// name of a receiver's type may match to be trusted.
pub fn finder(trusted: Vec<JavaRegex>) -> TypedHitFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .iter()
            .filter_map(|visit| report(visit, types, &trusted))
            .collect()
    })
}

fn report(visit: &Visit<'_>, types: &UnitTypeFacts, trusted: &[JavaRegex]) -> Option<Hit> {
    let parts = &visit.node.children;
    let inner = parts.first().filter(|first| {
        parts.len() >= CHAIN_PARTS && first.kind == EXPRESSION && is_dot(&parts[1])
    })?;
    if !is_untrusted_call(inner, &enclosing_class_name(visit), types)
        || result_type(inner, types).is_none()
        || types.members_of(&inner.span).is_none()
        || is_trusted(inner, types, trusted)
        || demeter_friends::is_own_element(visit, &inner.children[0])
        || demeter_friends::is_made_here(visit, &inner.children[0], types)
    {
        return None;
    }
    let shown = types
        .type_of(&inner.children[0].span)
        .map(|found| found.display())
        .unwrap_or_default();
    Some(Hit::with(inner.span, shown))
}

/// Whether `inner` is `value.call()` on a value of a known outside type.
fn is_untrusted_call(inner: &SyntaxNode, own: &str, types: &UnitTypeFacts) -> bool {
    let parts = &inner.children;
    if parts.len() != CHAIN_PARTS
        || parts[0].kind != EXPRESSION
        || !is_dot(&parts[1])
        || parts[2].kind != METHOD_CALL
    {
        return false;
    }
    let value = &parts[0];
    let written = text(value);
    if written == "this" || written == "super" || has_call(value) {
        return false;
    }
    types
        .type_of(&value.span)
        .is_some_and(|found| simple_name(&found.name) != own)
}

/// Whether the call `value.call()` is one the rule trusts.
fn is_trusted(inner: &SyntaxNode, types: &UnitTypeFacts, trusted: &[JavaRegex]) -> bool {
    let value = &inner.children[0];
    let kind = types
        .type_of(&value.span)
        .map(|found| found.name.clone())
        .unwrap_or_default();
    let result = result_type(inner, types).unwrap_or_default();
    kind == result
        || PLATFORM_PREFIXES
            .iter()
            .any(|prefix| kind.starts_with(prefix) || result.starts_with(prefix))
            || types
            .shape_of(&value.span)
            .is_some_and(|shape| shape.kind == TypeKind::Record)
            || is_container(&value.span, types)
            || is_container(&inner.span, types)
            || is_accessor(inner, types)
            || is_made_for_caller(inner, types)
            || trusted.iter().any(|pattern| pattern.is_whole_match(&kind))
}

/// Whether the type at `span` is a collection, a map, an iterator or a reactive stream by one of its supertypes.
fn is_container(span: &Span, types: &UnitTypeFacts) -> bool {
    types
        .members_of(span)
        .is_some_and(|members| members.ancestors.iter().any(|a| CONTAINERS.contains(&a.name.as_str())))
}

/// Whether the call only hands out data of its receiver: a getter, or a method that returns a
/// field or an object it made.
fn is_accessor(inner: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let called = name(&inner.children[2]);
    let arguments = call_arguments(inner).len();
    (arguments == 0 && is_getter(&called))
        || types
            .members_of(&inner.children[0].span)
            .is_some_and(|members| members.own_data_methods.iter().any(|(method, count)| *method == called && *count == arguments))
}

/// Whether the call makes the object for this caller: a static factory, or a builder's `build()`.
fn is_made_for_caller(inner: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&inner.span).is_some_and(|target| target.is_static)
        || (name(&inner.children[2]) == BUILD && call_arguments(inner).is_empty())
}

/// The name of the type a call returns, when it is known.
fn result_type(inner: &SyntaxNode, types: &UnitTypeFacts) -> Option<String> {
    types
        .type_of(&inner.span)
        .or_else(|| {
            types
                .call_target(&inner.span)
                .and_then(|target| target.return_type.as_ref())
        })
        .map(|found| found.name.clone())
}

/// `get` or `is` followed by an upper-case letter.
fn is_getter(method: &str) -> bool {
    ["get", "is"].iter().any(|prefix| {
        method
            .strip_prefix(prefix)
            .and_then(|rest| rest.chars().next())
            .is_some_and(char::is_uppercase)
    })
}

fn has_call(expression: &SyntaxNode) -> bool {
    expression
        .children
        .iter()
        .any(|child| child.kind == METHOD_CALL)
}

/// The name of the nearest class around a node, empty outside any class.
fn enclosing_class_name(visit: &Visit<'_>) -> String {
    visit
        .ancestors
        .iter()
        .rev()
        .find(|ancestor| ancestor.kind == CLASS)
        .map(|class| name(class))
        .unwrap_or_default()
}

fn is_dot(part: &SyntaxNode) -> bool {
    text(part) == "."
}
