//! Bytes added to shifted values with their sign.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

const BYTE_BITS: usize = 8;

const SUM_PARTS: usize = 3;

fn shifted_by_a_byte(operand: &SyntaxNode, shift: &Builtin) -> bool {
    shift.captures(&text(operand)).is_some_and(|found| {
        found
            .text(1)
            .parse::<usize>()
            .is_ok_and(|bits| bits >= BYTE_BITS)
    })
}

fn is_byte(operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .type_of(&operand.span)
        .is_some_and(|ty| ty.primitive && ty.name == "byte" && ty.array_depth == 0)
}

/// Reports `(x << 8) + b` where `b` is a byte, which sign-extends.
pub fn byte_add() -> TypedFind {
    let shift = pattern("<<(\\d+)\\)?$");
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|sum| {
                let parts = &sum.children;
                parts.len() == SUM_PARTS
                    && text(&parts[1]) == "+"
                    && (shifted_by_a_byte(&parts[0], &shift) && is_byte(&parts[2], types)
                        || shifted_by_a_byte(&parts[2], &shift) && is_byte(&parts[0], types))
            })
            .map(|sum| sum.span)
            .collect()
    })
}

/// What `byte-add` reads.
#[must_use]
pub fn byte_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}
