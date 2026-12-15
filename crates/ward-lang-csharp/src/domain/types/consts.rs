//! Reads an expression as a constant: literals, names, `A.B` paths, parentheses, unary minus and
//! the `+`, `-` and `*` of two of them. Every other form is not a constant this reads.

use super::literal;
use super::model::Const;
use crate::domain::syntax::{child, name_text, text};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::ConstantValue;

/// The constant `node` writes, with names left to be looked up.
pub(super) fn of(node: &SyntaxNode) -> Option<Const> {
    match (node.kind.as_str(), node.children.as_slice()) {
        ("literal", _) => literal::of(node)?.value.map(from_value),
        ("simple_name", _) => (child(node, "type_argument_list").is_none()).then(|| Const::Name(name_text(node))),
        ("parenthesized_expression", [_, inner, _]) => of(inner),
        ("unary_expression", [op, operand]) if text(op) == "-" => Some(Const::Neg(Box::new(of(operand)?))),
        ("primary_expression", [only]) => of(only),
        ("primary_expression", [owner, dot, member]) if text(dot) == "." && member.kind == "identifier" => path(owner, &text(member)),
        (_, [left, op, right]) if matches!(node.kind.as_str(), "shift_expression" | "operator_expression" | "range_expression") => binary(left, &text(op), right),
        (_, [only]) => of(only),
        _ => None,
    }
}

fn binary(left: &SyntaxNode, op: &str, right: &SyntaxNode) -> Option<Const> {
    let op = op.chars().next().filter(|c| matches!(c, '+' | '-' | '*') && op.len() == 1)?;
    Some(Const::Op(op, Box::new(of(left)?), Box::new(of(right)?)))
}

fn path(owner: &SyntaxNode, last: &str) -> Option<Const> {
    let mut names = match of(owner)? {
        Const::Name(first) => vec![first],
        Const::Path(names) => names,
        _ => return None,
    };
    names.push(last.to_owned());
    Some(Const::Path(names))
}

fn from_value(value: ConstantValue) -> Const {
    match value {
        ConstantValue::Text(text) => Const::Text(text),
        ConstantValue::Bool(flag) => Const::Bool(flag),
        ConstantValue::Long(number) => Const::Long(number),
        ConstantValue::Double(number) => Const::Double(number.to_bits()),
    }
}

/// The value of a constant that holds no name.
pub(super) fn literal_value(found: &Const) -> Option<ConstantValue> {
    match found {
        Const::Text(text) => Some(ConstantValue::Text(text.clone())),
        Const::Bool(flag) => Some(ConstantValue::Bool(*flag)),
        Const::Long(number) => Some(ConstantValue::Long(*number)),
        Const::Double(bits) => Some(ConstantValue::Double(f64::from_bits(*bits))),
        _ => None,
    }
}

/// `left op right` for two values, when the operator is defined on them.
pub(super) fn combine(op: char, left: ConstantValue, right: ConstantValue) -> Option<ConstantValue> {
    match (op, left, right) {
        ('+', ConstantValue::Text(a), ConstantValue::Text(b)) => Some(ConstantValue::Text(a + &b)),
        ('+', ConstantValue::Long(a), ConstantValue::Long(b)) => a.checked_add(b).map(ConstantValue::Long),
        ('-', ConstantValue::Long(a), ConstantValue::Long(b)) => a.checked_sub(b).map(ConstantValue::Long),
        ('*', ConstantValue::Long(a), ConstantValue::Long(b)) => a.checked_mul(b).map(ConstantValue::Long),
        _ => None,
    }
}

/// `-value`.
pub(super) fn negate(value: ConstantValue) -> Option<ConstantValue> {
    match value {
        ConstantValue::Long(number) => number.checked_neg().map(ConstantValue::Long),
        ConstantValue::Double(number) => Some(ConstantValue::Double(-number)),
        _ => None,
    }
}
