//! Arguments of `@CompileTimeConstant` parameters that are not constant.
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

const COMPILE_TIME_CONSTANT: &str = "com.google.errorprone.annotations.CompileTimeConstant";

/// The types whose `of` builds an immutable collection, constant when its elements are.
const IMMUTABLE_FACTORIES: [&str; 6] = [
    "java.util.List",
    "java.util.Set",
    "java.util.Map",
    "com.google.common.collect.ImmutableList",
    "com.google.common.collect.ImmutableSet",
    "com.google.common.collect.ImmutableMap",
];

fn constant_collection(argument: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let factory = types.call_target(&argument.span).is_some_and(|target| {
        target.name == "of"
            && target
                .declaring_type
                .as_ref()
                .is_some_and(|owner| IMMUTABLE_FACTORIES.contains(&owner.name.as_str()))
    });
    factory
        && crate::domain::checks::call_readers::call_arguments(argument)
            .into_iter()
            .all(|element| {
                types.constant(&element.span).is_some() || constant_collection(element, types)
            })
}

fn cannot_be_constant(argument: &SyntaxNode) -> bool {
    let non_constant = |node: &SyntaxNode| matches!(node.kind.as_str(), "methodCall" | "creator");
    non_constant(argument)
        || all_descendants(argument).into_iter().any(|node| {
            non_constant(node) || (node.kind == EXPRESSION && text(node).starts_with("new"))
        })
}

/// Reports an argument that cannot be constant for a `@CompileTimeConstant` parameter.
pub fn compile_time_constant() -> TypedFind {
    Box::new(|root, types| {
        let mut found = Vec::new();
        for visit in visits(root, &|kind| kind == EXPRESSION) {
            let Some(target) = types.call_target(&visit.node.span) else {
                continue;
            };
            for (index, argument) in crate::domain::checks::call_readers::call_arguments(visit.node)
                .into_iter()
                .enumerate()
            {
                let required = target
                    .parameter_annotations
                    .get(index)
                    .is_some_and(|annotations| {
                        annotations.iter().any(|a| a == COMPILE_TIME_CONSTANT)
                    });
                if required
                    && cannot_be_constant(argument)
                    && !constant_collection(argument, types)
                {
                    found.push(argument.span);
                }
            }
        }
        found
    })
}

/// What `compile-time-constant` reads.
#[must_use]
pub fn constant_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Constant])
}
