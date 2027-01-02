//! Absolute times built from `int` products.
use crate::domain::checks::finder_checks::{TypedFind, all_descendants, descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";

const METHOD_CALL: &str = "methodCall";

const IDENTIFIER: &str = "identifier";

const CREATOR: &str = "creator";

const SUM_PARTS: usize = 3;

const TIME_METHODS: [&str; 3] = ["ofEpochMilli", "ofEpochSecond", "setTime"];

fn only_argument(owner: &SyntaxNode) -> Option<&SyntaxNode> {
    let list = descendants(owner, "expressionList").into_iter().next()?;
    let arguments: Vec<&SyntaxNode> = list
        .children
        .iter()
        .filter(|c| c.kind == EXPRESSION)
        .collect();
    (arguments.len() == 1).then(|| arguments[0])
}

fn time_argument(time: &SyntaxNode) -> Option<&SyntaxNode> {
    if let Some(creator) = time.children.iter().find(|c| c.kind == CREATOR) {
        let date = all_descendants(creator).into_iter().any(|node| {
            let written = text(node);
            node.kind == "createdName" && written.ends_with("Date") && !written.ends_with("SqlDate")
        });
        return if date { only_argument(creator) } else { None };
    }
    time.children
        .iter()
        .filter(|c| c.kind == METHOD_CALL)
        .find(|c| {
            c.children
                .iter()
                .any(|id| id.kind == IDENTIFIER && TIME_METHODS.contains(&text(id).as_str()))
        })
        .and_then(only_argument)
}

fn int_product(argument: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    argument.children.len() == SUM_PARTS
        && text(&argument.children[1]) == "*"
        && types
            .type_of(&argument.span)
            .is_some_and(|ty| ty.primitive && ty.name == "int")
}

/// Reports an absolute time built from an `int` product, which overflows before it widens.
pub fn time_from_int() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|time| time_argument(time).is_some_and(|argument| int_product(argument, types)))
            .map(|time| time.span)
            .collect()
    })
}
