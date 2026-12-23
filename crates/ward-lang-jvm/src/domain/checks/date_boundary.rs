//! A `java.util.Date` at the border to code that asks for one or gives one: the conversions from
//! and to `Instant`, a new one handed to a parameter declared `Date`, and the time read from one
//! another type's method returned.
use super::bindings::{local_value, plain_name, reassigned, unwrapped, uses};
use super::call_exempt::{arguments_of, call_on, call_taking, called_name};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text};

const DATE: &str = "java.util.Date";
const TO_INSTANT: &str = "toInstant";
const GET_TIME: &str = "getTime";

/// Whether the call on `Date` at `visit` only crosses that border.
pub(super) fn date_boundary(visit: &Visit, types: &UnitTypeFacts) -> bool {
    types
        .call_target(&visit.node.span)
        .is_some_and(|target| match target.name.as_str() {
            "from" | TO_INSTANT => true,
            "<init>" => asked_for(visit, types) || held_for_askers(visit, types),
            GET_TIME => time_of_a_result(visit, types),
            _ => false,
        })
}

/// Whether the expression is an argument of a parameter that is declared `Date`.
fn asked_for(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let Some(call) = call_taking(visit) else {
        return false;
    };
    let at = arguments_of(call)
        .iter()
        .position(|argument| argument.span == visit.node.span);
    types
        .call_target(&call.span)
        .zip(at)
        .is_some_and(|(target, at)| takes_date(target, at))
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

fn is_date(ty: &TypeRef, depth: usize) -> bool {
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

/// Whether the expression gives a local that keeps it and is only handed to `Date` parameters or
/// turned into an `Instant`.
fn held_for_askers(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let Some((name, block)) = declared_as(visit) else {
        return false;
    };
    let found = uses(block, &name);
    !reassigned(block, &name)
        && !found.is_empty()
        && found
            .iter()
            .all(|used| asked_for(used, types) || read_by(used, &[TO_INSTANT]))
}

fn read_by(used: &Visit, methods: &[&str]) -> bool {
    call_on(used)
        .and_then(called_name)
        .is_some_and(|name| methods.contains(&name.as_str()))
}

/// Whether the `getTime()` at `visit` reads what a method of another type returned: through
/// parentheses or a cast, or through a local that is only read.
fn time_of_a_result(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let Some(receiver) = visit.node.children.first().map(unwrapped) else {
        return false;
    };
    if returned_by_another(receiver, types) {
        return true;
    }
    let (Some(name), Some((value, scope))) = (plain_name(receiver), local_value(visit, receiver))
    else {
        return false;
    };
    returned_by_another(unwrapped(value), types)
        && uses(scope, &name)
            .iter()
            .all(|used| read_by(used, &[GET_TIME, TO_INSTANT]))
}

fn returned_by_another(value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&value.span).is_some_and(|source| {
        source.name != "<init>"
            && source
                .declaring_type
                .as_ref()
                .is_some_and(|owner| owner.name != DATE)
    })
}
