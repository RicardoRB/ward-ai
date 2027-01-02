//! Java checks on literals and constructor calls that the syntax tree decides: a decimal literal
//! given to a `BigDecimal`, a negated zero, a floating point literal that holds more digits than
//! its type keeps, and the constructors of the wrapper classes.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, text, visits};

const EXPRESSION: &str = "expression";
const WRAPPERS: [&str; 8] = ["Integer", "Long", "Short", "Byte", "Character", "Boolean", "Float", "Double"];

/// The text of the type a `new` expression creates and its creator node, for a class creator
/// without a class body.
fn plain_creation(expression: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    let [new, creator] = expression.children.as_slice() else {
        return None;
    };
    if new.kind != "'new'" || creator.kind != "creator" {
        return None;
    }
    let rest = creator.child("classCreatorRest")?;
    if rest.child("classBody").is_some() {
        return None;
    }
    Some((text(creator.child("createdName")?), rest))
}

fn arguments_of(rest: &SyntaxNode) -> Vec<&SyntaxNode> {
    rest.child("arguments")
        .and_then(|a| a.child("expressionList"))
        .map(|list| kids(list, EXPRESSION))
        .unwrap_or_default()
}

fn literal_node(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    expression.child("primary")?.child("literal")?.child("floatLiteral")
}

fn signed_float(argument: &SyntaxNode) -> bool {
    match argument.children.as_slice() {
        [sign, inner] if matches!(sign.kind.as_str(), "'-'" | "'+'") => literal_node(inner).is_some(),
        _ => literal_node(argument).is_some(),
    }
}

/// A `BigDecimal` built from a floating point literal, which keeps the error of the double.
pub fn big_decimal_literal_double() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| {
                plain_creation(e).is_some_and(|(name, rest)| {
                    matches!(name.as_str(), "BigDecimal" | "java.math.BigDecimal")
                        && arguments_of(rest).first().is_some_and(|a| signed_float(a))
                })
            })
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

/// A wrapper class built with its constructor, which always allocates and is deprecated.
pub fn boxed_primitive_constructor() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| {
                plain_creation(e).is_some_and(|(name, rest)| {
                    let simple = name.strip_prefix("java.lang.").unwrap_or(&name);
                    WRAPPERS.contains(&simple) && arguments_of(rest).len() == 1
                })
            })
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

fn is_zero(literal: &str) -> bool {
    let digits = literal.trim_end_matches(['l', 'L']);
    !digits.is_empty() && digits.chars().all(|c| c == '0' || c == '_')
}

/// A minus sign on the integer literal zero: it is the integer 0, not a negative zero.
pub fn attempted_negative_zero() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| {
                let [sign, operand] = e.children.as_slice() else {
                    return false;
                };
                sign.kind == "'-'"
                    && operand
                        .children
                        .first()
                        .and_then(|p| p.child("literal"))
                        .and_then(|l| l.child("integerLiteral"))
                        .is_some_and(|n| is_zero(leaf_text_of(n).as_str()))
            })
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

fn leaf_text_of(node: &SyntaxNode) -> String {
    if node.children.is_empty() {
        leaf_text(node).to_owned()
    } else {
        text(node)
    }
}

/// The significant digits of the mantissa of a decimal literal and whether it is a `float`.
fn digits_of(literal: &str) -> Option<(String, bool)> {
    let clean: String = literal.chars().filter(|c| *c != '_').collect();
    if clean.starts_with("0x") || clean.starts_with("0X") {
        return None;
    }
    let single = clean.ends_with(['f', 'F']);
    let body = clean.trim_end_matches(['f', 'F', 'd', 'D']);
    let mantissa = body.split(['e', 'E']).next().unwrap_or_default();
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    Some((digits.trim_matches('0').to_owned(), single))
}

/// The shortest digits that give back the same value in the type of the literal.
fn shortest_digits(literal: &str, single: bool) -> Option<String> {
    let clean: String = literal.chars().filter(|c| *c != '_').collect();
    let body = clean.trim_end_matches(['f', 'F', 'd', 'D']);
    let shown = if single {
        let value: f32 = body.parse().ok()?;
        (value.is_finite() && value != 0.0).then(|| format!("{value:e}"))?
    } else {
        let value: f64 = body.parse().ok()?;
        (value.is_finite() && value != 0.0).then(|| format!("{value:e}"))?
    };
    let mantissa = shown.split('e').next().unwrap_or_default();
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    Some(digits.trim_matches('0').to_owned())
}

/// A floating point literal whose digits are not the ones its value is written with.
pub fn floating_point_literal_precision() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "floatLiteral")
            .into_iter()
            .map(|v| v.node)
            .filter(|n| {
                let written = leaf_text_of(n);
                digits_of(&written)
                    .and_then(|(digits, single)| Some((digits, shortest_digits(&written, single)?)))
                    .is_some_and(|(digits, shortest)| digits != shortest)
            })
            .map(|n| Hit::at(n.span))
            .collect()
    })
}
