//! A `+` that builds a `String` only to hand it to a `StringBuilder` or `StringBuffer`, which
//! could take each part by itself.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::strings::constant_variable::{Place, is_constant, literal, sum, unwrapped};
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::TypedFind;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const STRING: &str = "java.lang.String";

/// What the check reads from the facts.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Constant],
    )
}

/// A call of one of `names` of the `declaring` types whose only argument concatenates a string at
/// run time.
pub fn concatenation_in_append(
    declaring: BTreeSet<String>,
    names: BTreeSet<String>,
) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| {
                types
                    .call_target(&visit.node.span)
                    .is_some_and(|target| wanted(&declaring, &names, target))
                    && only_argument(visit.node)
                    .is_some_and(|argument| concatenates(argument, visit, types))
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn wanted(declaring: &BTreeSet<String>, names: &BTreeSet<String>, target: &CallTarget) -> bool {
    names.contains(&target.name)
        && target
            .declaring_type
            .as_ref()
            .is_some_and(|owner| declaring.contains(&owner.name))
}

/// The argument of a method call or a `new` that has exactly one.
fn only_argument(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let arguments = match kid(call, "creator") {
        Some(creator) => constructor_arguments(creator),
        None => call_arguments(call),
    };
    match arguments.as_slice() {
        [only] => Some(only),
        _ => None,
    }
}

fn constructor_arguments(creator: &SyntaxNode) -> Vec<&SyntaxNode> {
    kid(creator, "classCreatorRest")
        .and_then(|rest| kid(rest, "arguments"))
        .and_then(|arguments| kid(arguments, "expressionList"))
        .map(|list| {
            list.children
                .iter()
                .filter(|node| node.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default()
}

/// Whether the expression is a `+` that gives a new string each time it runs.
fn concatenates(argument: &SyntaxNode, call: &Visit, types: &UnitTypeFacts) -> bool {
    let expression = unwrapped(argument);
    if sum(expression).is_none() || types.constant(&expression.span).is_some() {
        return false;
    }
    let mut operands = Vec::new();
    collect_operands(expression, &mut operands);
    let string = match types.type_of(&expression.span) {
        Some(ty) => ty.name == STRING && ty.array_depth == 0,
        None => operands.iter().any(|operand| is_string_literal(operand)),
    };
    let place = Place {
        ancestors: &call.ancestors,
        node: call.node,
    };
    string
        && !operands
            .iter()
            .all(|operand| is_constant(operand, place, types))
}

fn collect_operands<'a>(expression: &'a SyntaxNode, operands: &mut Vec<&'a SyntaxNode>) {
    let inner = unwrapped(expression);
    match sum(inner) {
        Some(sides) => sides
            .into_iter()
            .for_each(|side| collect_operands(side, operands)),
        None => operands.push(inner),
    }
}

fn is_string_literal(operand: &SyntaxNode) -> bool {
    literal(operand).is_some_and(|literal| {
        kid(literal, "STRING_LITERAL").is_some() || kid(literal, "TEXT_BLOCK").is_some()
    })
}
