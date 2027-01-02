//! A new `Date` compared with one a declaration gave: the other side asks for a `Date`, since
//! `before`, `after` and `compareTo` of `Date` take nothing else.
use crate::domain::checks::bindings::{local_value, plain_name, unwrapped};
use crate::domain::checks::call_readers::{arguments_of, call_on, called_name};
use crate::domain::checks::dates::date_boundary::{DATE, only_for_askers};
use crate::domain::checks::dates::date_reads::comes_from_declaration;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::Visit;

const COMPARISONS: [&str; 3] = ["before", "after", "compareTo"];

/// Whether the expression at `visit` is compared, as the receiver, with a `Date` that a
/// declaration gave.
pub(super) fn compared_with_declared(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let Some(comparison) = call_on(visit) else {
        return false;
    };
    let above = visit.ancestors[..visit.ancestors.len() - 1].to_vec();
    against_declared(
        &Visit {
            node: comparison,
            ancestors: above,
        },
        types,
    )
}

/// Whether the comparison at `visit` is of a new `Date`, written there or held in a local that
/// only goes where a `Date` is asked for, with a `Date` that a declaration gave.
pub(super) fn new_date_compared(visit: &Visit, types: &UnitTypeFacts) -> bool {
    if !against_declared(visit, types) {
        return false;
    }
    let Some(receiver) = visit.node.children.first().map(unwrapped) else {
        return false;
    };
    if is_new_date(receiver, types) {
        return true;
    }
    let (Some(name), Some((value, scope))) = (plain_name(receiver), local_value(visit, receiver))
    else {
        return false;
    };
    is_new_date(unwrapped(value), types) && only_for_askers(visit, scope, &name, types)
}

fn is_comparison(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    called_name(call).is_some_and(|name| COMPARISONS.contains(&name.as_str()))
        && types.call_target(&call.span).is_some_and(|target| {
            target
                .declaring_type
                .as_ref()
                .is_some_and(|owner| owner.name == DATE)
        })
}

fn against_declared(visit: &Visit, types: &UnitTypeFacts) -> bool {
    is_comparison(visit.node, types)
        && arguments_of(visit.node)
            .first()
            .is_some_and(|other| comes_from_declaration(visit, other, types))
}

fn is_new_date(expression: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&expression.span).is_some_and(|target| {
        target.name == "<init>"
            && target
                .declaring_type
                .as_ref()
                .is_some_and(|owner| owner.name == DATE)
    })
}
