//! A charset named by a value the program computes: a parameter, the result of a call or a field
//! that is no constant. Only a name written in the code can be spelled wrong there.
use super::bindings::{Binding, plain_name, reassigned, resolve, unwrapped};
use super::call_exempt::arguments_of;
use super::jnodes::kids;
use super::support::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text};

/// How many locals a constant is followed through.
const MAX_LOCALS: usize = 4;

/// Whether the charset name of the call at `visit` is not proven to be a compile-time constant.
pub(super) fn computed_charset_name(visit: &Visit, types: &UnitTypeFacts) -> bool {
    types
        .call_target(&visit.node.span)
        .and_then(|target| charset_argument(target, visit.node))
        .is_none_or(|name| !is_constant(visit, name, types, MAX_LOCALS))
}

/// The argument of the call's `String` parameter, the one that names the charset.
fn charset_argument<'a>(target: &CallTarget, call: &'a SyntaxNode) -> Option<&'a SyntaxNode> {
    let at = target
        .parameters
        .iter()
        .position(|p| p.name == "java.lang.String" && p.array_depth == 0)?;
    arguments_of(call).get(at).copied()
}

/// Whether the only argument of the call at `visit` is a constant: a literal, a constant field or
/// local, a choice between constants, or a `@CompileTimeConstant` parameter.
pub(super) fn constant_argument(visit: &Visit, types: &UnitTypeFacts) -> bool {
    match arguments_of(visit.node).as_slice() {
        [only] => is_constant(visit, only, types, MAX_LOCALS),
        _ => false,
    }
}

fn is_constant(visit: &Visit, value: &SyntaxNode, types: &UnitTypeFacts, locals: usize) -> bool {
    let value = unwrapped(value);
    if let [_, question, then, colon, otherwise] = value.children.as_slice()
        && question.kind == "'?'"
        && colon.kind == "':'"
    {
        return is_constant(visit, then, types, locals) && is_constant(visit, otherwise, types, locals);
    }
    let Some(name) = plain_name(value) else {
        return types.constant(&value.span).is_some();
    };
    match resolve(visit, &name) {
        Some(Binding::Local {
            value: Some(first),
            scope,
        }) => locals > 0 && !reassigned(scope, &name) && is_constant(visit, first, types, locals - 1),
        Some(Binding::Local { value: None, .. }) => false,
        Some(Binding::Parameter) => declared_constant(visit, &name),
        Some(Binding::Field) | None => types.constant(&value.span).is_some(),
    }
}

/// Whether the parameter is annotated `@CompileTimeConstant`, so every caller gives a constant.
/// Only the parameters of the nearest method or constructor are read.
fn declared_constant(visit: &Visit, name: &str) -> bool {
    let method = visit.ancestors.iter().rev().find(|node| {
        matches!(node.kind.as_str(), "methodDeclaration" | "constructorDeclaration")
    });
    method
        .into_iter()
        .flat_map(|method| kids(method, "formalParameters"))
        .flat_map(all_descendants)
        .filter(|node| node.kind == "formalParameter")
        .any(|parameter| {
            kids(parameter, "variableDeclaratorId")
                .iter()
                .any(|id| text(id) == name)
                && kids(parameter, "variableModifier")
                .iter()
                .any(|modifier| text(modifier).ends_with("CompileTimeConstant"))
        })
}
