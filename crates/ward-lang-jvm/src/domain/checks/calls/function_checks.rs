//! Checks that read what a lambda or a method reference returns, and what a stubbed method may
//! throw. A type the typer could not tell is never reported.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use crate::domain::checks::type_compat::{expressions, receiver_of};
use crate::domain::checks::call_readers::invoked_name;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const COMPARATOR: &str = "java.util.Comparator";
const NUMERIC: [&str; 3] = ["int", "long", "double"];
const MOCKITO: &str = "org.mockito.";
const STUBBING_STARTS: [&str; 2] = ["when", "given"];
const THROWERS: [&str; 3] = ["thenThrow", "willThrow", "doThrow"];
const UNCHECKED: [&str; 2] = ["java.lang.RuntimeException", "java.lang.Error"];

/// What these checks read.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION, "typeType"],
        &[FactKind::Call, FactKind::Type, FactKind::Members, FactKind::Throws],
    )
}

/// `Comparator.comparing(f)` where `f` returns a primitive number: the key is boxed and compared
/// as an object, and `comparingInt`, `comparingLong` or `comparingDouble` avoids it.
pub fn boxing_comparator() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| compares_boxed(call, types))
            .map(|call| call.span)
            .collect()
    })
}

fn compares_boxed(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(target) = types.call_target(&call.span) else { return false };
    let comparator = target.declaring_type.as_ref().is_some_and(|t| t.name == COMPARATOR);
    if !(comparator && target.is_static && target.name == "comparing" && target.parameters.len() == 1) {
        return false;
    }
    let arguments = call_arguments(call);
    let [key] = arguments.as_slice() else { return false };
    types.function_result(&key.span).is_some_and(|result| result.array_depth == 0 && NUMERIC.contains(&result.name.as_str()))
}

/// A checked exception that a stubbed method of a mock does not declare, so the mock library
/// rejects it when the test runs.
pub fn mock_illegal_throws() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .flat_map(|node| illegal_arguments(node, types))
            .collect()
    })
}

/// The exception arguments of a stubbing call `node` that the stubbed method cannot throw.
fn illegal_arguments(node: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let Some((thrower, stubbed)) = stubbing(node, types) else { return Vec::new() };
    if !types.thrown_complete(&stubbed.span) {
        return Vec::new();
    }
    let declared: Vec<&str> = types.at(&stubbed.span).more.thrown.iter().map(|t| t.name.as_str()).collect();
    call_arguments(thrower)
        .into_iter()
        .filter(|argument| thrown_type(argument, types).is_some_and(|ancestry| illegal(&ancestry, &declared)))
        .map(|argument| argument.span)
        .collect()
}

/// The call that names the exceptions and the call of the stubbed method, for
/// `when(mock.m()).thenThrow(x)` and `doThrow(x).when(mock).m()`.
fn stubbing<'a>(node: &'a SyntaxNode, types: &UnitTypeFacts) -> Option<(&'a SyntaxNode, &'a SyntaxNode)> {
    let name = invoked_name(node);
    let from_mockito = |call: &SyntaxNode| {
        types.call_target(&call.span).and_then(|t| t.declaring_type.as_ref()).is_some_and(|t| t.name.starts_with(MOCKITO))
    };
    if THROWERS.contains(&name.as_str()) && from_mockito(node) {
        let opening = receiver_of(node).filter(|r| STUBBING_STARTS.contains(&invoked_name(r).as_str()));
        if let Some(stubbed) = opening.and_then(|open| call_arguments(open).first().copied()) {
            return Some((node, stubbed));
        }
    }
    let when = receiver_of(node).filter(|r| invoked_name(r) == "when" && call_arguments(r).len() == 1)?;
    let thrower = receiver_of(when).filter(|r| THROWERS.contains(&invoked_name(r).as_str()) && from_mockito(r))?;
    Some((thrower, node))
}

/// The names of the exception type that an argument gives and of everything it extends, for
/// `new X(..)`, a value of type `X` and `X.class`.
fn thrown_type(argument: &SyntaxNode, types: &UnitTypeFacts) -> Option<Vec<String>> {
    let carrier = all_descendants(argument)
        .into_iter()
        .find(|n| n.kind == "typeType" && n.span.end_offset() <= argument.span.end_offset())
        .filter(|_| argument_text_is_class_literal(argument));
    let span = carrier.map_or(argument.span, |c| c.span);
    let own = types.type_of(&span)?;
    let members = types.members_of(&span)?;
    let mut names = vec![own.name.clone()];
    names.extend(members.ancestors.iter().map(|a| a.name.clone()));
    Some(names)
}

fn argument_text_is_class_literal(argument: &SyntaxNode) -> bool {
    ward_analysis_engine::domain::check::text(argument).ends_with(".class")
}

fn illegal(ancestry: &[String], declared: &[&str]) -> bool {
    let throwable = ancestry.iter().any(|n| n == "java.lang.Throwable");
    let unchecked = ancestry.iter().any(|n| UNCHECKED.contains(&n.as_str()));
    throwable && !unchecked && !declared.iter().any(|d| ancestry.iter().any(|n| n == d))
}
