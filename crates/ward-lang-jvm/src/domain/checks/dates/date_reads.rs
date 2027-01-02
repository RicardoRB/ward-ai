//! A read of a `Date` that a declaration gave: a parameter, or what a method returned. The code
//! did not choose the type, and reading it is what it can do with it.
use crate::domain::checks::bindings::{Binding, local_value, plain_name, reassigned, resolve, unwrapped, uses};
use crate::domain::checks::call_readers::{call_on, called_name};
use crate::domain::checks::dates::date_boundary::{DATE, TO_INSTANT, is_date};
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{Visit, text};

/// The methods of `Date` that only read it and are not deprecated.
pub(super) const READS: [&str; 4] = ["getTime", "before", "after", "compareTo"];

/// Whether the read at `visit` is of a `Date` that another declaration gave.
pub(super) fn declared_elsewhere(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let Some(receiver) = visit.node.children.first().map(unwrapped) else {
        return false;
    };
    if comes_from_declaration(visit, receiver, types) {
        return true;
    }
    match local_value(visit, receiver) {
        Some((value, scope)) => {
            returned_by_another(unwrapped(value), types) && only_read(scope, receiver)
        }
        None => returned_by_another(receiver, types),
    }
}

/// Whether a declaration gave the `Date`: it is a parameter of the enclosing method, or what a
/// method declared to return `Date`, or with an unknown declaration, gave, possibly held in a
/// local.
pub(super) fn comes_from_declaration(
    visit: &Visit,
    expression: &SyntaxNode,
    types: &UnitTypeFacts,
) -> bool {
    let expression = unwrapped(expression);
    is_parameter(visit, expression, types)
        || is_result(expression, types)
        || local_value(visit, expression)
            .is_some_and(|(value, _)| is_result(unwrapped(value), types))
}

/// Whether the expression names a `Date` parameter of the enclosing method or constructor that
/// keeps what the caller gave.
fn is_parameter(visit: &Visit, expression: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(name) = plain_name(expression) else {
        return false;
    };
    let callable = visit
        .ancestors
        .iter()
        .rev()
        .find(|n| matches!(n.kind.as_str(), "methodDeclaration" | "constructorDeclaration"));
    callable.is_some_and(|callable| {
        declares_parameter(callable, &name)
            && matches!(resolve(visit, &name), Some(Binding::Parameter))
            && !reassigned(callable, &name)
            && types
                .type_of(&expression.span)
                .is_some_and(|ty| is_date(ty, 0))
    })
}

fn declares_parameter(callable: &SyntaxNode, name: &str) -> bool {
    kid(callable, "formalParameters").is_some_and(|list| {
        all_descendants(list)
            .into_iter()
            .filter(|n| n.kind == "variableDeclaratorId")
            .any(|id| text(id) == name)
    })
}

/// Whether the value is what a method declared to return `Date` gave, a type argument of its
/// receiver included, or what a method with an unknown declaration gave.
fn is_result(value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    if kid(value, "methodCall").is_none() {
        return false;
    }
    types.call_target(&value.span).is_none_or(|source| {
        source.name != "<init>"
            && types
                .type_of(&value.span)
                .is_some_and(|ty| is_date(ty, 0))
    })
}

/// Whether a method that `Date` does not declare gave the value, whatever it says it returns.
fn returned_by_another(value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&value.span).is_some_and(|source| {
        source.name != "<init>"
            && source
                .declaring_type
                .as_ref()
                .is_some_and(|owner| owner.name != DATE)
    })
}

/// Whether every use of the local named by `receiver` reads it.
fn only_read(scope: &SyntaxNode, receiver: &SyntaxNode) -> bool {
    plain_name(receiver).is_some_and(|name| {
        uses(scope, &name).iter().all(|used| {
            call_on(used)
                .and_then(called_name)
                .is_some_and(|method| READS.contains(&method.as_str()) || method == TO_INSTANT)
        })
    })
}
