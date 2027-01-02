//! `equals` between an array and what can never be one.
use crate::domain::checks::finder_checks::{TypedFind, descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    TypeRef, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";

const METHOD_CALL: &str = "methodCall";

const IDENTIFIER: &str = "identifier";

const ARRAY_SUPERTYPES: [&str; 3] = [
    "java.lang.Object",
    "java.lang.Cloneable",
    "java.io.Serializable",
];

fn array_types_differ(left: &TypeRef, right: &TypeRef, arrays_vs_other: bool) -> bool {
    let (left_array, right_array) = (left.array_depth > 0, right.array_depth > 0);
    if arrays_vs_other {
        let other = if left_array { right } else { left };
        return left_array != right_array && !ARRAY_SUPERTYPES.contains(&other.name.as_str());
    }
    left_array
        && right_array
        && (left.primitive || right.primitive)
        && (left.array_depth != right.array_depth || left.name != right.name)
}

fn equals_mismatch(call: &SyntaxNode, types: &UnitTypeFacts, arrays_vs_other: bool) -> bool {
    let (Some(receiver), Some(invoked)) = (
        call.children.first().filter(|part| part.kind == EXPRESSION),
        call.children.iter().find(|part| part.kind == METHOD_CALL),
    ) else {
        return false;
    };
    let arguments: Vec<&SyntaxNode> = descendants(invoked, "expressionList")
        .first()
        .map(|list| {
            list.children
                .iter()
                .filter(|c| c.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default();
    let named_equals = invoked
        .children
        .iter()
        .any(|c| c.kind == IDENTIFIER && text(c) == "equals");
    if arguments.len() != 1 || !named_equals {
        return false;
    }
    matches!(
        (types.type_of(&receiver.span), types.type_of(&arguments[0].span)),
        (Some(l), Some(r)) if array_types_differ(l, r, arrays_vs_other)
    )
}

/// Reports `a.equals(b)` where no value can be both: `arrays_vs_other` selects an array against a
/// type no array has, otherwise two arrays of different primitive element types or depths.
pub fn array_equals(arrays_vs_other: bool) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|call| equals_mismatch(call, types, arrays_vs_other))
            .map(|call| call.span)
            .collect()
    })
}
