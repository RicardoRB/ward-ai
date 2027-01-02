//! Static methods called through an expression.
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::{Hit, TypedHitFind};
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

/// What `static-qualified-using-expression` reads.
#[must_use]
pub fn static_qualified_need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call, FactKind::Type])
}

/// A static method called through an expression instead of its type.
pub fn static_qualified_using_expression() -> TypedHitFind {
    Box::new(|root, types| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter_map(|visit| {
                let call = visit.node;
                let target = types.call_target(&call.span).filter(|t| t.is_static)?;
                let first = call.children.first().filter(|c| c.kind == "expression")?;
                kid(call, "methodCall")?;
                types.type_of(&first.span)?;
                Some(Hit::with(call.span, target.name.clone()))
            })
            .collect()
    })
}
