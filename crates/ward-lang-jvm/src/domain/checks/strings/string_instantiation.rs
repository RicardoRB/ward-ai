//! `new String` of a string.
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

const CREATOR: &str = "creator";

const STRING_TYPE: &str = "java.lang.String";

fn copies_a_string(creator: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let string = creator.children.iter().any(|part| {
        part.kind == "createdName" && matches!(text(part).as_str(), "String" | STRING_TYPE)
    });
    let arguments: Vec<&SyntaxNode> = creator
        .children
        .iter()
        .filter(|part| part.kind == "classCreatorRest")
        .flat_map(all_descendants)
        .find(|node| node.kind == "expressionList")
        .map(|list| {
            list.children
                .iter()
                .filter(|c| c.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default();
    string && arguments.len() == 1 && is_string(arguments[0], types)
}

fn is_string(argument: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    text(argument).starts_with('"')
        || types
            .type_of(&argument.span)
            .is_some_and(|ty| ty.name == STRING_TYPE && ty.array_depth == 0)
}

/// Reports `new String(x)` where `x` is already a string; it starts at `new`.
pub fn string_instantiation() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == CREATOR)
            .into_iter()
            .filter(|visit| copies_a_string(visit.node, types))
            .map(|visit| visit.ancestors.last().map_or(visit.node.span, |up| up.span))
            .collect()
    })
}

/// What `string-instantiation` reads.
#[must_use]
pub fn string_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}
