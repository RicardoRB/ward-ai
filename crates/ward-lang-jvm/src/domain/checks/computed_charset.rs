//! A charset named by a value the program computes: a parameter, the result of a call or a field
//! that is no constant. Only a name written in the code can be spelled wrong there.
use super::bindings::{Binding, plain_name, reassigned, resolve, unwrapped};
use super::call_exempt::arguments_of;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use ward_analysis_engine::domain::check::Visit;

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

fn is_constant(visit: &Visit, value: &SyntaxNode, types: &UnitTypeFacts, locals: usize) -> bool {
    let value = unwrapped(value);
    let Some(name) = plain_name(value) else {
        return types.constant(&value.span).is_some();
    };
    match resolve(visit, &name) {
        Some(Binding::Local {
            value: Some(first),
            scope,
        }) => locals > 0 && !reassigned(scope, &name) && is_constant(visit, first, types, locals - 1),
        Some(Binding::Local { value: None, .. } | Binding::Parameter) => false,
        Some(Binding::Field) | None => types.constant(&value.span).is_some(),
    }
}
