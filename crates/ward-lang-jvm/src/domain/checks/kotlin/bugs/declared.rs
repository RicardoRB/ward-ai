//! The checks of what a declaration says and what its body does: an expression-bodied function
//! that returns `Unit` without saying so, and a call of a deprecated declaration. Both read type
//! facts, and a fact the resolver could not give is no finding.
use super::platform::{has_written_type, initializer, is_override};
use super::{POSTFIX, nodes};
use crate::domain::checks::finder_checks::{TypedCheck, TypedFind};
use ward_analysis_api::domain::types::{CallTarget, FactKind};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const FUNCTION: &str = "functionDeclaration";
const DEPRECATED: [&str; 3] = ["Deprecated", "kotlin.Deprecated", "java.lang.Deprecated"];

/// An expression-bodied function with no written return type whose body is a call that returns
/// `Unit` (`void` in the facts): the type is implied by the callee, so a change of the callee
/// changes the function's type. An override is no finding, since its supertype fixes the type.
#[must_use]
pub fn implicit_unit_return_type(message: String) -> TypedCheck {
    let need = FactNeed::of(&["expression"], &[FactKind::Call]);
    let find: TypedFind = Box::new(|root, types| {
        nodes(root, FUNCTION)
            .into_iter()
            .filter(|function| !is_override(function) && !has_written_type(function))
            .filter(|function| {
                initializer(function)
                    .filter(|value| text(value).ends_with(')'))
                    .and_then(|value| types.call_target(&value.span))
                    // a constructor returns `void` in the facts, but the call gives its class
                    .filter(|target| target.name != "<init>")
                    .and_then(|target| target.return_type.as_ref())
                    .is_some_and(|returned| returned.name == "void" && returned.array_depth == 0)
            })
            .map(|function| function.span)
            .collect()
    });
    TypedCheck::new(message, need, find)
}

fn is_deprecated(target: &CallTarget) -> bool {
    target.annotations.iter().any(|name| DEPRECATED.contains(&name.as_str()))
}

/// A name followed by its arguments. The chain `a.b()` holds the call `b()` as a node of its own,
/// and the chain itself is not a call, so each call is read once.
fn is_call(node: &ward_analysis_api::domain::ir::SyntaxNode) -> bool {
    matches!(node.children.as_slice(), [_, operation, ..] if operation.children.first().is_some_and(|part| part.kind == "callSuffix"))
}

/// A call whose target carries `@Deprecated`, outside a declaration that is deprecated itself or
/// suppresses the warning. A call whose target is unknown is never reported.
#[must_use]
pub fn deprecation(message: String) -> TypedCheck {
    let need = FactNeed::of(&[POSTFIX], &[FactKind::Call]);
    let find: TypedFind = Box::new(|root, types| {
        visits(root, &|kind| kind == POSTFIX)
            .into_iter()
            .filter(|visit| is_call(visit.node))
            .filter(|visit| types.call_target(&visit.node.span).is_some_and(is_deprecated))
            .filter(|visit| !visit.ancestors.iter().any(|ancestor| declares_acceptance(ancestor)))
            .map(|visit| visit.node.span)
            .collect()
    });
    TypedCheck::new(message, need, find)
}

/// A declaration whose own modifier list holds a deprecation or its suppression.
fn declares_acceptance(node: &ward_analysis_api::domain::ir::SyntaxNode) -> bool {
    matches!(node.kind.as_str(), FUNCTION | "classDeclaration" | "propertyDeclaration")
        && node
            .children
            .iter()
            .filter(|part| part.kind.ends_with("ModifierList") || part.kind == "modifierList")
            .any(accepts_deprecated_in)
}

fn accepts_deprecated_in(list: &ward_analysis_api::domain::ir::SyntaxNode) -> bool {
    nodes(list, "annotation").into_iter().any(|annotation| {
        let written = text(annotation);
        written.starts_with("@Deprecated") || written.starts_with("@kotlin.Deprecated") || (written.starts_with("@Suppress") && written.contains("DEPRECATION"))
    })
}
