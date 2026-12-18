//! The value of a binding's initializer when it is a constant expression (#1291): numbers, signs,
//! parentheses and `+ - * / %` of integers. It is what a lint that moves a number to another type
//! needs to know about the range of its source. Anything else has no value here, so the lint stays
//! silent: a call, a runtime value, and a named constant too, whose own type a binding that copies
//! it cannot change.
use super::usage::primitive;
use ra_ap_syntax::ast::{self, AstToken, LiteralKind};

/// A number the initializer is worth.
pub(super) enum Number {
    Integer(i128),
    /// The digits of a float literal, without sign, separators or suffix.
    Float(String),
}

/// A constant value, and the number type its text writes (a suffix, or the type of a constant).
pub(super) struct Constant {
    pub(super) number: Number,
    pub(super) written: Option<&'static str>,
}

/// The value of `expr`.
pub(super) fn evaluate(expr: &ast::Expr) -> Option<Constant> {
    match expr {
        ast::Expr::Literal(literal) => literal_value(literal),
        ast::Expr::ParenExpr(inner) => evaluate(&inner.expr()?),
        ast::Expr::PrefixExpr(prefix) if prefix.op_kind() == Some(ast::UnaryOp::Neg) => negate(evaluate(&prefix.expr()?)?),
        ast::Expr::BinExpr(binary) => arithmetic(binary),
        _ => None,
    }
}

fn literal_value(literal: &ast::Literal) -> Option<Constant> {
    match literal.kind() {
        LiteralKind::IntNumber(number) => {
            let suffix = number.suffix();
            if suffix.is_some_and(|suffix| primitive(suffix).is_none()) {
                return None;
            }
            let value = i128::try_from(number.value().ok()?).ok()?;
            Some(Constant { number: Number::Integer(value), written: suffix.and_then(primitive) })
        }
        LiteralKind::FloatNumber(number) => {
            let written = match number.suffix() {
                Some("f32") => Some("f32"),
                Some("f64") => Some("f64"),
                Some(_) => return None,
                None => None,
            };
            let digits: String = number.text().trim_end_matches(number.suffix().unwrap_or_default()).chars().filter(|digit| *digit != '_').collect();
            Some(Constant { number: Number::Float(digits), written })
        }
        _ => None,
    }
}

fn negate(value: Constant) -> Option<Constant> {
    match value.number {
        Number::Integer(amount) => Some(Constant { number: Number::Integer(amount.checked_neg()?), written: value.written }),
        // The sign does not change what a float literal rounds to.
        Number::Float(_) => Some(value),
    }
}

fn arithmetic(binary: &ast::BinExpr) -> Option<Constant> {
    let Some(ast::BinaryOp::ArithOp(operation)) = binary.op_kind() else { return None };
    let left = evaluate(&binary.lhs()?)?;
    let right = evaluate(&binary.rhs()?)?;
    let (Number::Integer(left_value), Number::Integer(right_value)) = (&left.number, &right.number) else { return None };
    let written = match (left.written, right.written) {
        (Some(one), Some(other)) if one != other => return None,
        (one, other) => one.or(other),
    };
    let value = match operation {
        ast::ArithOp::Add => left_value.checked_add(*right_value)?,
        ast::ArithOp::Sub => left_value.checked_sub(*right_value)?,
        ast::ArithOp::Mul => left_value.checked_mul(*right_value)?,
        ast::ArithOp::Div => left_value.checked_div(*right_value)?,
        ast::ArithOp::Rem => left_value.checked_rem(*right_value)?,
        ast::ArithOp::Shl | ast::ArithOp::Shr | ast::ArithOp::BitXor | ast::ArithOp::BitOr | ast::ArithOp::BitAnd => return None,
    };
    Some(Constant { number: Number::Integer(value), written })
}
