//! A `java.util.Date` at the border to code that asks for one or gives one: the conversions from
//! and to `Instant`, a new one handed to a declaration that is, or may be, `Date`, and a read of
//! one a declaration gave.
use crate::domain::checks::bindings::{reassigned, unwrapped, uses};
use crate::domain::checks::call_readers::{arguments_of, call_on, call_taking, called_name};
use crate::domain::checks::dates::date_comparisons::{compared_with_declared, new_date_compared};
use crate::domain::checks::dates::date_elements::element_is_date;
use crate::domain::checks::dates::date_reads::{READS, declared_elsewhere};
use crate::domain::checks::jnodes::{kid, kids};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};

pub(super) const DATE: &str = "java.util.Date";
pub(super) const TO_INSTANT: &str = "toInstant";

/// Whether the call on `Date` at `visit` only crosses that border.
pub(crate) fn date_boundary(visit: &Visit, types: &UnitTypeFacts) -> bool {
    types
        .call_target(&visit.node.span)
        .is_some_and(|target| match target.name.as_str() {
            "from" | TO_INSTANT => true,
            "<init>" => {
                asked_for(visit, types)
                    || held_for_askers(visit, types)
                    || made_for_askers(visit, types)
                    || compared_with_declared(visit, types)
            }
            "clone" => asked_for(&wrapping(visit), types),
            name if READS.contains(&name) => {
                declared_elsewhere(visit, types) || new_date_compared(visit, types)
            }
            _ => false,
        })
}

/// The place of the largest expression that only casts or parenthesizes the one at `visit`:
/// `(Date) day.clone()` for the call in it.
fn wrapping<'a>(visit: &Visit<'a>) -> Visit<'a> {
    let up = &visit.ancestors;
    let call = unwrapped(visit.node).span;
    let outside = up
        .iter()
        .rposition(|node| node.kind != "primary" && unwrapped(node).span != call)
        .map_or(0, |at| at + 1);
    let widest = up[outside..].iter().position(|node| node.kind == "expression");
    widest.map_or_else(
        || Visit { node: visit.node, ancestors: up.clone() },
        |at| Visit { node: up[outside + at], ancestors: up[..outside + at].to_vec() },
    )
}

/// How the call that takes an expression declares the parameter it goes to.
#[derive(PartialEq)]
enum HandedTo {
    /// The expression is no argument.
    Nothing,
    /// A call whose declaration is unknown, which may ask for `Date`.
    Unknown,
    /// A parameter that is `Date`.
    Date,
    /// A parameter of another type.
    Other,
}

fn handed_to(visit: &Visit, types: &UnitTypeFacts) -> HandedTo {
    let Some(call) = call_taking(visit) else {
        return HandedTo::Nothing;
    };
    let Some(target) = types.call_target(&call.span) else {
        return HandedTo::Unknown;
    };
    let at = arguments_of(call)
        .iter()
        .position(|argument| argument.span == visit.node.span);
    match at {
        Some(at) if takes_date(target, at) || element_is_date(call, target, at, types) => {
            HandedTo::Date
        }
        _ => HandedTo::Other,
    }
}

/// Whether the expression is an argument of a parameter that is, or may be, declared `Date`.
fn asked_for(visit: &Visit, types: &UnitTypeFacts) -> bool {
    matches!(handed_to(visit, types), HandedTo::Unknown | HandedTo::Date)
}

fn takes_date(target: &CallTarget, at: usize) -> bool {
    let variable = target.is_varargs && at + 1 >= target.parameters.len();
    let parameter = if variable {
        target.parameters.last()
    } else {
        target.parameters.get(at)
    };
    parameter.is_some_and(|p| is_date(p, usize::from(variable)))
}

pub(super) fn is_date(ty: &TypeRef, depth: usize) -> bool {
    ty.name == DATE && ty.array_depth == depth
}

/// The name a declaration gives the expression at `visit`, with the block that holds it.
fn declared_as<'a>(visit: &Visit<'a>) -> Option<(String, &'a SyntaxNode)> {
    let up = &visit.ancestors;
    let at = up.iter().rposition(|node| node.kind == "blockStatement")?;
    let block = *up.get(at.checked_sub(1)?)?;
    let kinds: Vec<&str> = up[at + 1..].iter().map(|n| n.kind.as_str()).collect();
    let holder = match kinds.as_slice() {
        ["localVariableDeclaration"] => *up.last()?,
        ["localVariableDeclaration", "variableDeclarators", "variableDeclarator", "variableInitializer"] => {
            up[up.len() - 2]
        }
        _ => return None,
    };
    let identifier = holder.children.iter().find_map(|child| match child.kind.as_str() {
        "identifier" => Some(child),
        "variableDeclaratorId" => child.children.first(),
        _ => None,
    })?;
    Some((text(identifier), block))
}

/// Whether the expression gives a local that only goes where a `Date` is asked for.
fn held_for_askers(visit: &Visit, types: &UnitTypeFacts) -> bool {
    declared_as(visit).is_some_and(|(name, block)| only_for_askers(visit, block, &name, types))
}

/// Whether a private method returns the expression, and every call of it in the file goes where a
/// `Date` is asked for: `token.setExpiration(expiration())`.
fn made_for_askers(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let up = &visit.ancestors;
    let returned = up.last().is_some_and(|holder| {
        holder.kind == "statement" && holder.children.first().is_some_and(|word| text(word) == "return")
    });
    let (true, Some(root), Some(name)) = (returned, up.first(), private_method(up)) else {
        return false;
    };
    let calls: Vec<Visit> = visits(root, &|kind| kind == "expression")
        .into_iter()
        .filter(|call| called_name(call.node).is_some_and(|called| called == name))
        .collect();
    !calls.is_empty() && calls.iter().all(|call| asked_for(call, types))
}

/// The name of the method that directly holds the code under `up`, when it is private.
fn private_method(up: &[&SyntaxNode]) -> Option<String> {
    const HOLDERS: [&str; 3] = ["methodDeclaration", "constructorDeclaration", "lambdaExpression"];
    let at = up.iter().rposition(|node| HOLDERS.contains(&node.kind.as_str()))?;
    let method = up[at];
    let member = up[..at].iter().rev().find(|node| node.kind == "classBodyDeclaration")?;
    let private = kids(member, "modifier").into_iter().any(|modifier| text(modifier) == "private");
    (method.kind == "methodDeclaration" && private)
        .then(|| kid(method, "identifier").map(text))
        .flatten()
}

/// Whether the local `name` of `scope`, seen from `visit`, keeps its value and is handed to a call
/// that may ask for `Date`, or is only handed to `Date` parameters, turned into an `Instant` and
/// compared with a `Date` a declaration gave.
pub(super) fn only_for_askers(
    visit: &Visit,
    scope: &SyntaxNode,
    name: &str,
    types: &UnitTypeFacts,
) -> bool {
    let above: Vec<&SyntaxNode> = visit
        .ancestors
        .iter()
        .copied()
        .take_while(|node| node.span != scope.span || node.kind != scope.kind)
        .collect();
    let found: Vec<Visit> = uses(scope, name)
        .into_iter()
        .map(|used| Visit {
            node: used.node,
            ancestors: above.iter().copied().chain(used.ancestors).collect(),
        })
        .collect();
    if reassigned(scope, name) || found.is_empty() {
        return false;
    }
    found
        .iter()
        .any(|used| handed_to(used, types) == HandedTo::Unknown)
        || found.iter().all(|used| {
            handed_to(used, types) == HandedTo::Date
                || turned_to_instant(used)
                || compared_with_declared(used, types)
        })
}

fn turned_to_instant(used: &Visit) -> bool {
    call_on(used)
        .and_then(called_name)
        .is_some_and(|name| name == TO_INSTANT)
}
