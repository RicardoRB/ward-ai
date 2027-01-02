//! Java checks that read the type of a receiver or of a parameter: a `null` given where an
//! `Optional` is declared, and `iterator` of a stream taken as a method reference.
use crate::domain::tree_shapes::BINARY_PARTS;
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const OPTIONALS: [&str; 4] = ["java.util.Optional", "java.util.OptionalInt", "java.util.OptionalLong", "java.util.OptionalDouble"];
const STREAMS: [&str; 4] = [
    "java.util.stream.Stream",
    "java.util.stream.IntStream",
    "java.util.stream.LongStream",
    "java.util.stream.DoubleStream",
];

/// What the checks of this module read from the facts.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

fn is_null_literal(argument: &ward_analysis_api::domain::ir::SyntaxNode) -> bool {
    text(argument) == "null"
}

/// A `null` literal given for a parameter the called method declares as an `Optional`.
pub fn null_optional() -> TypedFind {
    Box::new(|root, types| {
        let mut found = Vec::new();
        for visit in visits(root, &|kind| kind == EXPRESSION) {
            if kid(visit.node, "methodCall").is_none() {
                continue;
            }
            let arguments = call_arguments(visit.node);
            if !arguments.iter().any(|argument| is_null_literal(argument)) {
                continue;
            }
            let Some(target) = types.call_target(&visit.node.span) else { continue };
            for (at, (argument, parameter)) in arguments.iter().zip(&target.parameters).enumerate() {
                // A parameter declared `@Nullable` accepts the `null`.
                let nullable = target.parameter_annotations.get(at).is_some_and(|all| all.iter().any(|a| a.rsplit(['.', '@']).next() == Some("Nullable")));
                if !nullable && is_null_literal(argument) && parameter.array_depth == 0 && OPTIONALS.contains(&parameter.name.as_str()) {
                    found.push(argument.span);
                }
            }
        }
        found
    })
}

/// `stream::iterator`, which makes an `Iterable` that can be walked once.
pub fn stream_to_iterable() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| {
                let parts = &visit.node.children;
                parts.len() == BINARY_PARTS
                    && parts[1].kind == "'::'"
                    && parts[2].kind == "identifier"
                    && text(&parts[2]) == "iterator"
                    && parts[0].kind == EXPRESSION
            })
            .filter(|visit| {
                types.type_of(&visit.node.children[0].span).is_some_and(|ty| ty.array_depth == 0 && STREAMS.contains(&ty.name.as_str()))
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}
