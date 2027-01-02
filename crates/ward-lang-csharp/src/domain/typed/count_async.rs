//! `count-async-instead-of-any-async`: an awaited Entity Framework `CountAsync` or `LongCountAsync`
//! that is only compared with zero or one to ask whether any element exists (`> 0`, `!= 0`,
//! `== 0`, `>= 1` and the same with the operands swapped). The call must resolve to the
//! extension methods of `EntityFrameworkQueryableExtensions`; `AnyAsync` stops at the first row.

use super::library::{FACT_KINDS, as_call, call_of, core};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("count-async-instead-of-any-async", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const EXTENSIONS: &str = "Microsoft.EntityFrameworkCore.EntityFrameworkQueryableExtensions";

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if let Some(span) = existence_check(node, types) {
        found.push(span);
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

/// The span of the count call when `node` compares it with zero or one as an existence check.
fn existence_check(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<Span> {
    let [left, op, right] = node.children.as_slice() else { return None };
    if node.kind != "operator_expression" {
        return None;
    }
    let operator = text(op);
    let (call, literal, operator) = match (counted(left, types), integer(right)) {
        (Some(call), Some(literal)) => (call, literal, operator),
        _ => (counted(right, types)?, integer(left)?, mirrored(&operator)?.to_owned()),
    };
    asks_existence(&operator, literal).then_some(call)
}

fn mirrored(operator: &str) -> Option<&'static str> {
    Some(match operator {
        ">" => "<",
        "<" => ">",
        ">=" => "<=",
        "<=" => ">=",
        "==" => "==",
        "!=" => "!=",
        _ => return None,
    })
}

/// Whether `count <operator> literal` tells only whether the count is zero.
fn asks_existence(operator: &str, literal: u32) -> bool {
    match literal {
        0 => matches!(operator, ">" | "!=" | "==" | "<="),
        1 => matches!(operator, ">=" | "<"),
        _ => false,
    }
}

/// The span of the call of `await <count call>`, with or without parentheses.
fn counted(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<Span> {
    let inner = unparenthesized(core(node));
    if inner.kind != "await_expression" {
        return None;
    }
    let call = as_call(core(inner.children.get(1)?))?;
    (matches!(call.name.as_str(), "CountAsync" | "LongCountAsync") && call_of(types, call.node, EXTENSIONS).is_some()).then_some(call.node.span)
}

fn unparenthesized(node: &SyntaxNode) -> &SyntaxNode {
    match node.children.as_slice() {
        [open, inner, close] if node.kind == "parenthesized_expression" && text(open) == "(" && text(close) == ")" => unparenthesized(core(inner)),
        _ => node,
    }
}

fn integer(node: &SyntaxNode) -> Option<u32> {
    let inner = core(node);
    if inner.kind != "literal" {
        return None;
    }
    text(inner).trim_end_matches(['l', 'L']).parse().ok()
}
