//! Casts of number literals and absolute values that stay negative.
use crate::domain::checks::node_readers::{has, literal_of, called};
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";

/// The type text and the operand of a cast to a primitive type.
fn primitive_cast(expression: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    let [open, ty, close, operand] = expression.children.as_slice() else {
        return None;
    };
    (open.kind == "'('" && close.kind == "')'" && ty.kind == "typeType" && kid(ty, "primitiveType").is_some())
        .then(|| (text(ty), operand))
}

fn unsigned_literal(operand: &SyntaxNode) -> Option<&SyntaxNode> {
    match operand.children.as_slice() {
        [sign, inner] if sign.kind == "'-'" => literal_of(inner),
        _ => literal_of(operand),
    }
}

/// A cast of a negative number literal to `char`.
pub fn negative_char_literal() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| {
                primitive_cast(e).is_some_and(|(ty, operand)| {
                    ty == "char" && has(operand, "'-'") && unsigned_literal(operand).is_some()
                })
            })
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

/// A cast of an `int` literal to `long`.
pub fn int_literal_cast() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| {
                primitive_cast(e).is_some_and(|(ty, operand)| {
                    ty == "long"
                        && unsigned_literal(operand).is_some_and(|literal| {
                            kid(literal, "integerLiteral").is_some_and(|n| !text(n).ends_with(['l', 'L']))
                        })
                })
            })
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

/// `Math.abs` of a value that can be `Integer.MIN_VALUE` or `Long.MIN_VALUE`, such as a random
/// number or a comparison result.
pub fn math_absolute_negative() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| absolute_of_unbounded(e))
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

fn argument_count(call: &SyntaxNode) -> usize {
    kid(call, "arguments")
        .and_then(|a| kid(a, "expressionList"))
        .map_or(0, |list| kids(list, EXPRESSION).len())
}

fn absolute_of_unbounded(expression: &SyntaxNode) -> bool {
    let Some((receiver, call, name)) = called(expression) else {
        return false;
    };
    if name != "abs" || !matches!(text(receiver).as_str(), "Math" | "java.lang.Math" | "StrictMath") {
        return false;
    }
    let Some(list) = kid(call, "arguments").and_then(|a| kid(a, "expressionList")) else {
        return false;
    };
    let [only] = list.children.as_slice() else {
        return false;
    };
    called(only).is_some_and(|(_, inner, method)| {
        matches!((method.as_str(), argument_count(inner)), ("nextInt" | "nextLong", 0) | ("compareTo", 1) | ("compare", 2))
    })
}
