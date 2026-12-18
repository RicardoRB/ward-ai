//! A `long` value passed where the resolved method or constructor takes a `double` or a `float`: the implicit
//! widening can drop low bits. A call whose target or argument types are unknown, a variable
//! arity call and a numeric literal are never reported.
use super::call_match::{call_arguments, need};
use super::jnodes::kid;
use super::support::TypedFind;
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const METHOD_CALL: &str = "methodCall";
const LONG: &str = "long";

/// What the check reads: the call target and the type of each argument.
#[must_use]
pub fn long_need() -> FactNeed {
    need()
}

/// The finder for arguments of type `long` that a parameter of the primitive type `to` receives.
pub fn long_widened_to(to: String) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .iter()
                        .flat_map(|visit| widened(visit.node, types, &to))
            .collect()
    })
}

fn widened(call: &SyntaxNode, types: &UnitTypeFacts, to: &str) -> Vec<ward_analysis_api::domain::ir::Span> {
    let Some(target) = types.call_target(&call.span).filter(|t| !t.is_varargs) else {
        return Vec::new();
    };
    let arguments = arguments_of(call);
    if arguments.len() != target.parameters.len() {
        return Vec::new();
    }
    arguments
        .into_iter()
        .zip(&target.parameters)
        .filter(|(argument, parameter)| is_primitive(parameter, to) && is_long(argument, types))
        .map(|(argument, _)| argument.span)
        .collect()
}

/// The arguments of a method call or of an object creation; none for any other expression.
fn arguments_of(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    if node.children.iter().any(|c| c.kind == METHOD_CALL) {
        return call_arguments(node);
    }
    kid(node, "creator")
        .and_then(|creator| kid(creator, "classCreatorRest"))
        .and_then(|rest| kid(rest, "arguments"))
        .and_then(|arguments| kid(arguments, "expressionList"))
        .map(|list| list.children.iter().filter(|c| c.kind == EXPRESSION).collect())
        .unwrap_or_default()
}

fn is_primitive(ty: &TypeRef, name: &str) -> bool {
    ty.primitive && ty.array_depth == 0 && ty.name == name
}

fn is_long(argument: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let literal = text(argument).starts_with(|c: char| c.is_ascii_digit());
    !literal && types.type_of(&argument.span).is_some_and(|ty| is_primitive(ty, LONG))
}
