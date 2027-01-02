//! Indexes outside a constant string.
use crate::domain::checks::finder_checks::{TypedFind, descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    ConstantValue, FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

const METHOD_CALL: &str = "methodCall";

const IDENTIFIER: &str = "identifier";

fn constant_integer(argument: &SyntaxNode, types: &UnitTypeFacts) -> Option<i64> {
    match types.constant(&argument.span)? {
        ConstantValue::Long(n) => Some(*n),
        ConstantValue::Double(d) => Some(*d as i64),
        _ => None,
    }
}

fn substring_outside(length: i64, index: &[i64]) -> bool {
    match index {
        [from] => *from < 0 || *from > length,
        [from, to] => *from < 0 || *to > length || from > to,
        _ => false,
    }
}

fn range_violated(method: &str, length: i64, index: &[i64]) -> bool {
    match method {
        "charAt" | "codePointAt" => matches!(index, [at] if *at < 0 || *at >= length),
        "substring" => substring_outside(length, index),
        _ => false,
    }
}

fn string_out_of_range(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (Some(receiver), Some(invoked)) = (
        call.children.first().filter(|part| part.kind == EXPRESSION),
        call.children.iter().find(|part| part.kind == METHOD_CALL),
    ) else {
        return false;
    };
    let Some(ConstantValue::Text(constant)) = types.constant(&receiver.span) else {
        return false;
    };
    let length = i64::try_from(constant.encode_utf16().count()).unwrap_or(i64::MAX);
    let method = invoked
        .children
        .iter()
        .find(|c| c.kind == IDENTIFIER)
        .map(text)
        .unwrap_or_default();
    let arguments: Vec<&SyntaxNode> = descendants(invoked, "expressionList")
        .first()
        .map(|list| {
            list.children
                .iter()
                .filter(|c| c.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default();
    let indexes: Option<Vec<i64>> = arguments
        .iter()
        .map(|a| constant_integer(a, types))
        .collect();
    indexes.is_some_and(|index| range_violated(&method, length, &index))
}

/// Reports `charAt`, `codePointAt` and `substring` of a constant string with an index outside it.
pub fn string_range() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|call| string_out_of_range(call, types))
            .map(|call| call.span)
            .collect()
    })
}

/// What `string-range` reads.
#[must_use]
pub fn string_range_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Constant])
}

#[cfg(test)]
mod range_tests {
    use super::{range_violated, substring_outside};

    #[test]
    fn a_substring_range_must_lie_inside_the_string_and_be_ordered() {
        assert!(substring_outside(5, &[-1]) && substring_outside(5, &[6]) && !substring_outside(5, &[5]));
        assert!(substring_outside(5, &[-1, 2]) && substring_outside(5, &[0, 6]) && substring_outside(5, &[3, 2]));
        assert!(!substring_outside(5, &[1, 4]) && !substring_outside(5, &[]));
    }

    #[test]
    fn a_character_index_must_be_inside_the_string() {
        assert!(range_violated("charAt", 3, &[3]) && range_violated("codePointAt", 3, &[-1]));
        assert!(!range_violated("charAt", 3, &[2]) && !range_violated("charAt", 3, &[]));
        assert!(range_violated("substring", 3, &[4]) && !range_violated("trim", 3, &[9]));
    }
}
