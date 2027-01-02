//! A charset named by a value the program computes: a parameter, the result of a call or a field
//! that is no constant. Only a name written in the code can be spelled wrong there.
use crate::domain::checks::bindings::{Binding, plain_name, reassigned, resolve, unwrapped};
use crate::domain::checks::calls::call_exempt::arguments_of;
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::scope::referred;
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, ConstantValue, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text};

/// How many locals a constant is followed through.
const MAX_LOCALS: usize = 4;

/// Whether the charset name of the call at `visit` is not proven to be a compile-time constant.
pub(crate) fn computed_charset_name(visit: &Visit, types: &UnitTypeFacts) -> bool {
    types
        .call_target(&visit.node.span)
        .and_then(|target| charset_argument(target, visit.node))
        .is_none_or(|name| !is_constant(visit, name, types, MAX_LOCALS) || has_no_constant(name, types))
}

/// Charsets of the JDK that `StandardCharsets` has no constant for, so only a name reaches them.
/// Any other name is one of its constants or may be spelled wrong.
fn has_no_constant(name: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let written = match types.constant(&name.span) {
        Some(ConstantValue::Text(value)) => value.clone(),
        _ => text(name).trim_matches('"').to_owned(),
    };
    let upper = written.to_ascii_uppercase();
    ["WINDOWS-125", "CP", "MS", "IBM", "KOI8-", "EUC-", "GB", "BIG5", "SHIFT_JIS", "UTF-32", "X-"]
        .iter()
        .any(|family| upper.starts_with(family))
        || upper.strip_prefix("ISO-8859-").is_some_and(|part| part != "1")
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
pub(crate) fn constant_argument(visit: &Visit, types: &UnitTypeFacts) -> bool {
    match arguments_of(visit.node).as_slice() {
        [only] => is_constant(visit, only, types, MAX_LOCALS) || named_as_constant(visit, only),
        _ => false,
    }
}

/// Whether `value` is a name in capitals that means a final field, or nothing this file declares,
/// such as a static import. A parameter or a local of such a name is what it is declared as.
fn named_as_constant<'a>(visit: &Visit<'a>, value: &'a SyntaxNode) -> bool {
    let capitals = plain_name(value).is_some_and(|name| {
        name.starts_with(|c: char| c.is_ascii_uppercase())
            && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    });
    let Some(root) = visit.ancestors.first().filter(|_| capitals) else {
        return false;
    };
    referred(root, &visit.ancestors, value)
        .is_none_or(|found| found.body.is_some() && (found.has("final") || found.of_interface()))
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
