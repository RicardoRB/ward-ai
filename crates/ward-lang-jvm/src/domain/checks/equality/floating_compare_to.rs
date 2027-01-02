//! `compareTo` written by hand over floating operands.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::name;
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

const COMPARE_NAMES: [&str; 2] = ["compareTo", "compare"];

const METHOD_DECLARATION: &str = "methodDeclaration";

const FLOATING: [&str; 4] = ["float", "double", "java.lang.Float", "java.lang.Double"];

fn floating_operand(conditional: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(first) = conditional
        .children
        .first()
        .and_then(|condition| condition.children.first())
    else {
        return false;
    };
    types
        .type_of(&first.span)
        .is_some_and(|ty| ty.array_depth == 0 && FLOATING.contains(&ty.name.as_str()))
}

/// Reports `a < b ? -1 : a > b ? 1 : 0` in `compareTo` or `compare` over floating operands.
pub fn floating_compare_to() -> TypedFind {
    let idiom = pattern("^(.+)<(.+)\\?-1:\\1>\\2\\?1:0$|^(.+)>(.+)\\?1:\\3<\\4\\?-1:0$");
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| idiom.is_whole_match(&text(visit.node)))
            .filter(|visit| {
                let method = visit
                    .ancestors
                    .iter()
                    .rfind(|a| a.kind == METHOD_DECLARATION);
                method.is_some_and(|m| COMPARE_NAMES.contains(&name(m).as_str()))
                    && floating_operand(visit.node, types)
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}
