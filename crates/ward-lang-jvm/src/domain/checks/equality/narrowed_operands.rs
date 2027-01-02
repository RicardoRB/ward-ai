//! `a.equals(b)` where the code around the call has tested with `instanceof` that the operands
//! are strings, so the comparison is by value although their declared types do not say so.
use crate::domain::checks::calls::call_match::call_arguments;
use crate::domain::checks::dominance::{dominated, member_start, written_targets};
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text};

const STRING: &str = "java.lang.String";
const EXPRESSION: &str = "expression";
const TYPE_TYPE: &str = "typeType";

/// Whether `visit` is `a.equals(b)` with a receiver a test has narrowed to `String`, and an
/// argument that is a `String` by its type or by such a test.
pub(crate) fn compared_as_strings(
    visit: &Visit,
    target: &CallTarget,
    types: &UnitTypeFacts,
) -> bool {
    let call = visit.node;
    if target.name != "equals" {
        return false;
    }
    let arguments = call_arguments(call);
    let (Some(receiver), [argument]) = (call.children.first(), arguments.as_slice()) else {
        return false;
    };
    let narrowed = |operand: &SyntaxNode| {
        variable(operand).is_some_and(|name| narrowed(&visit.ancestors, call, &name, types))
    };
    let is_string = types
        .type_of(&argument.span)
        .is_some_and(|ty| ty.name == STRING && ty.array_depth == 0);
    narrowed(receiver) && (is_string || narrowed(argument))
}

/// The name a lone variable reads.
fn variable(expression: &SyntaxNode) -> Option<String> {
    let primary = match expression.children.as_slice() {
        [only] if expression.kind == EXPRESSION => only,
        _ => return None,
    };
    match primary.children.as_slice() {
        [name] if name.kind == "identifier" => Some(text(name)),
        _ => None,
    }
}

/// Whether a test that dominates `call` in its member found `name` to be a `String`, and the
/// member never writes the name.
fn narrowed(
    ancestors: &[&SyntaxNode],
    call: &SyntaxNode,
    name: &str,
    types: &UnitTypeFacts,
) -> bool {
    let Some(start) = member_start(ancestors) else {
        return false;
    };
    let written = written_targets(ancestors[start])
        .into_iter()
        .any(|(target, _)| variable(target).is_some_and(|n| n == name));
    !written && dominated(ancestors, call, &|condition, truth| is_string_test(condition, truth, name, types))
}

/// Whether `condition` having the value `truth` is `name instanceof String`.
fn is_string_test(condition: &SyntaxNode, truth: bool, name: &str, types: &UnitTypeFacts) -> bool {
    matches!(
        condition.children.as_slice(),
        [left, operator, right] if truth
            && text(operator) == "instanceof"
            && variable(left).is_some_and(|n| n == name)
            && is_string(right, types)
    )
}

fn is_string(tested: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let written = if tested.kind == TYPE_TYPE {
        Some(tested)
    } else {
        all_descendants(tested)
            .into_iter()
            .find(|node| node.kind == TYPE_TYPE)
    };
    written
        .and_then(|node| types.type_of(&node.span))
        .is_some_and(|ty| ty.name == STRING && ty.array_depth == 0)
}
