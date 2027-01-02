//! What several subjects read of a call: its arguments, its name and the call around a place.

use crate::domain::checks::finder_checks::descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::TypeRef;
use ward_analysis_engine::domain::check::Visit;

/// The name of the method a call invokes.
pub(crate) fn invoked_name(call: &SyntaxNode) -> String {
    call.children
        .iter()
        .find(|part| part.kind == "methodCall")
        .and_then(|invoked| invoked.children.iter().find(|c| c.kind == "identifier"))
        .map(ward_analysis_engine::domain::check::text)
        .unwrap_or_default()
}

const EXPRESSION: &str = "expression";

const METHOD_CALL: &str = "methodCall";

const EXPRESSION_LIST: &str = "expressionList";

/// Whether a `null` passed for this variadic parameter can only be the whole array, as the elements
/// are primitive.
#[must_use]
pub fn takes_only_the_array(parameter: &TypeRef) -> bool {
    parameter.primitive && parameter.array_depth == 1
}

/// The argument expressions of a call, in order.
#[must_use]
pub fn call_arguments(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    call.children
        .iter()
        .filter(|part| part.kind == METHOD_CALL)
        .flat_map(|method| descendants(method, EXPRESSION_LIST))
        .next()
        .map(|list| {
            list.children
                .iter()
                .filter(|node| node.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default()
}

/// The argument expressions of a method call or of a `new` expression, in order.
pub(crate) fn arguments_of(expression: &SyntaxNode) -> Vec<&SyntaxNode> {
    let holder = expression.children.iter().find_map(|part| match part.kind.as_str() {
        "methodCall" => Some(part),
        "creator" => part.children.iter().find(|c| c.kind == "classCreatorRest"),
        _ => None,
    });
    holder
        .and_then(|h| h.children.iter().find(|c| c.kind == "arguments"))
        .and_then(|arguments| descendants(arguments, EXPRESSION_LIST).into_iter().next())
        .map(|list| {
            list.children
                .iter()
                .filter(|node| node.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default()
}

/// The method or constructor call of which the node at `visit` is an argument, as the call's
/// expression.
pub(crate) fn call_taking<'a>(visit: &Visit<'a>) -> Option<&'a SyntaxNode> {
    let mut up = visit.ancestors.iter().rev();
    if up.next()?.kind != EXPRESSION_LIST || up.next()?.kind != "arguments" {
        return None;
    }
    let call = match up.next()?.kind.as_str() {
        "methodCall" => up.next()?,
        "classCreatorRest" => {
            up.next()?;
            up.next()?
        }
        _ => return None,
    };
    (call.kind == EXPRESSION).then_some(*call)
}

/// The name of the method a node calls on its receiver: `b` in `a.b()`.
pub(crate) fn called_name(expression: &SyntaxNode) -> Option<String> {
    let call = expression.children.iter().find(|c| c.kind == "methodCall")?;
    let identifier = call.children.iter().find(|c| c.kind == "identifier")?;
    Some(ward_analysis_engine::domain::check::text(identifier))
}

/// The expression that calls a method on the node at `visit`: `node.m()` in `node.m()`.
pub(crate) fn call_on<'a>(visit: &Visit<'a>) -> Option<&'a SyntaxNode> {
    let parent = *visit.ancestors.last()?;
    let receives = parent.kind == EXPRESSION
        && parent.children.first().is_some_and(|first| first.span == visit.node.span);
    (receives && called_name(parent).is_some()).then_some(parent)
}
