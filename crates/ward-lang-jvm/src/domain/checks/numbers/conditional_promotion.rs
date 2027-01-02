//! Conditionals that promote boxed numbers of different types.
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";

const BOXES: [&str; 7] = [
    "java.lang.Byte",
    "java.lang.Short",
    "java.lang.Character",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Float",
    "java.lang.Double",
];

const CONDITIONAL_PARTS: usize = 5;

fn box_of<'a>(result: &SyntaxNode, types: &'a UnitTypeFacts) -> Option<&'a str> {
    types
        .type_of(&result.span)
        .filter(|ty| ty.array_depth == 0 && !ty.primitive)
        .map(|ty| ty.name.as_str())
        .filter(|name| BOXES.contains(name))
}

/// Reports `c ? boxedA : boxedB` with boxed numbers of different types.
pub fn conditional_promotion() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|node| {
                let parts = &node.children;
                parts.len() == CONDITIONAL_PARTS
                    && text(&parts[1]) == "?"
                    && text(&parts[3]) == ":"
                    && {
                        let (then, otherwise) =
                            (box_of(&parts[2], types), box_of(&parts[4], types));
                        then.is_some() && otherwise.is_some() && then != otherwise
                    }
            })
            .map(|node| node.span)
            .collect()
    })
}
