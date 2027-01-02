//! Resources closed by hand in `finally`.
use crate::domain::checks::bindings::{Binding, plain_name, resolve, unwrapped};
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

const AUTO_CLOSEABLE: &str = "java.lang.AutoCloseable";

fn closeable(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(receiver) = call.children.first().filter(|part| part.kind == EXPRESSION) else {
        return false;
    };
    let own = types
        .type_of(&receiver.span)
        .is_some_and(|ty| ty.name == AUTO_CLOSEABLE);
    own || types
        .members_of(&receiver.span)
        .is_some_and(|members| members.ancestors.iter().any(|ty| ty.name == AUTO_CLOSEABLE))
}

/// Reports `x.close()` in a `finally` block where `x` is an `AutoCloseable` local variable or
/// parameter of the method.
pub fn close_in_finally() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| visit.ancestors.iter().any(|a| a.kind == "finallyBlock"))
            .filter(|visit| closes_own(visit) && closeable(visit.node, types))
            .map(|visit| visit.node.span)
            .collect()
    })
}

/// Whether the expression is `name.close()`, possibly through a cast, on a local variable or a
/// parameter.
fn closes_own(visit: &Visit<'_>) -> bool {
    let [receiver, dot, call] = visit.node.children.as_slice() else {
        return false;
    };
    let closes = call.kind == "methodCall"
        && matches!(call.children.as_slice(), [method, arguments]
            if text(method) == "close" && arguments.children.len() == 2);
    closes
        && text(dot) == "."
        && plain_name(unwrapped(receiver)).is_some_and(|name| {
            matches!(resolve(visit, &name), Some(Binding::Local { .. } | Binding::Parameter))
        })
}

/// What `close-in-finally` reads.
#[must_use]
pub fn close_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type, FactKind::Members])
}
