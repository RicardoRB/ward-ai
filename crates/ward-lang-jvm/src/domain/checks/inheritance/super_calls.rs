//! Overrides that must call `super`, and calls of `@ForOverride` methods.
use crate::domain::checks::jnodes::name;
use crate::domain::checks::finder_checks::{Hit, TypedFind, TypedHitFind};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

const MARKERS: [&str; 2] = ["OverridingMethodsMustInvokeSuper", "OverrideMustInvoke"];

const FOR_OVERRIDE: &str = "com.google.errorprone.annotations.ForOverride";

const METHOD_DECLARATION: &str = "methodDeclaration";

fn overrides_marked(method: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .at(&method.span)
        .more.overrides
        .iter()
        .flat_map(|target| target.annotations.iter())
        .any(|annotation| MARKERS.contains(&annotation.rsplit('.').next().unwrap_or(annotation)))
}

/// Reports an override of a method that must be invoked through `super` which does not call it.
pub fn must_invoke_super() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == METHOD_DECLARATION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|method| {
                overrides_marked(method, types)
                    && !text(method).contains(&format!("super.{}(", name(method)))
            })
            .map(|method| method.span)
            .collect()
    })
}

/// What `must-invoke-super` reads.
#[must_use]
pub fn super_need() -> FactNeed {
    FactNeed::of(&[METHOD_DECLARATION], &[FactKind::Overrides])
}

fn simple_type_name(qualified: &str) -> &str {
    qualified.rsplit(['.', '$']).next().unwrap_or(qualified)
}

/// Reports a call of a `@ForOverride` method from outside its declaring class.
pub fn for_override() -> TypedHitFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| {
                let written = text(visit.node);
                written.ends_with(')') && !written.starts_with("super.")
            })
            .filter_map(|visit| {
                let target = types.call_target(&visit.node.span)?;
                let declaring = simple_type_name(&target.declaring_type.as_ref()?.name);
                let inside = visit
                    .ancestors
                    .iter()
                    .any(|a| a.kind == "classDeclaration" && name(a) == declaring);
                (target.annotations.iter().any(|a| a == FOR_OVERRIDE) && !inside)
                    .then(|| Hit::with(visit.node.span, target.name.clone()))
            })
            .collect()
    })
}
