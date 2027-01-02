//! Checks of arithmetic and comparisons that the numeric types make wrong: a constant that
//! overflows `int` or `long`, single-precision arithmetic, a lossy `compare`, a size compared with
//! zero, and a comparison of a small integral variable that no value can change.
use crate::domain::checks::calls::call_match::call_arguments;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, TypedHitFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

/// The most decimal digits a number can have and still fit in an `int`.
const MAX_INT_DIGITS: usize = 9;

const EXPRESSION: &str = "expression";
const INT_BITS: u32 = 32;
const LONG_BITS: u32 = 64;

#[derive(Clone, Copy)]
struct Value {
    number: i128,
    is_long: bool,
    overflow: bool,
}

fn bit_length(number: i128) -> u32 {
    if number >= 0 {
        128 - number.leading_zeros()
    } else {
        128 - (!number).leading_zeros()
    }
}

impl Value {
    const fn of(number: i128, is_long: bool) -> Self {
        Self {
            number,
            is_long,
            overflow: false,
        }
    }

    fn fits(self) -> bool {
        bit_length(self.number) < if self.is_long { LONG_BITS } else { INT_BITS }
    }

    fn combine(self, other: Self, result: i128) -> Self {
        let wide = self.is_long || other.is_long;
        let exact = Self {
            number: result,
            is_long: wide,
            overflow: self.overflow || other.overflow,
        };
        Self {
            overflow: exact.overflow || !exact.fits(),
            ..exact
        }
    }
}

fn named(written: &str) -> Option<Value> {
    match written {
        "Integer.MAX_VALUE" => Some(Value::of(i128::from(i32::MAX), false)),
        "Integer.MIN_VALUE" => Some(Value::of(i128::from(i32::MIN), false)),
        "Long.MAX_VALUE" => Some(Value::of(i128::from(i64::MAX), true)),
        "Long.MIN_VALUE" => Some(Value::of(i128::from(i64::MIN), true)),
        _ => None,
    }
}

/// An arithmetic expression of integer constants whose exact value does not fit its type.
pub fn constant_overflow() -> FindBoxed {
    Box::new(|root, _| {
        let mut found = Vec::new();
        collect(root, &mut found);
        found
    })
}

fn collect(node: &SyntaxNode, found: &mut Vec<Hit>) {
    if node.kind == EXPRESSION
        && let Some(value) = evaluate(node)
    {
        if value.overflow {
            found.push(Hit::at(node.span));
        }
        return;
    }
    for child in &node.children {
        collect(child, found);
    }
}

fn evaluate(node: &SyntaxNode) -> Option<Value> {
    if let Some(value) = named(&text(node)) {
        return Some(value);
    }
    match node.children.as_slice() {
        [only] => primary(only),
        [sign, operand] => negated(sign, operand),
        [left, op, right] => binary(left, op, right),
        _ => None,
    }
}

fn primary(node: &SyntaxNode) -> Option<Value> {
    if node.kind != "primary" {
        return None;
    }
    match node.children.as_slice() {
        [only] if only.kind == "literal" => literal(&text(only)),
        [_, inner, _] if inner.kind == EXPRESSION => evaluate(inner),
        _ => None,
    }
}

fn negated(sign: &SyntaxNode, operand: &SyntaxNode) -> Option<Value> {
    if text(sign) != "-" || operand.kind != EXPRESSION {
        return None;
    }
    let value = evaluate(operand)?;
    Some(value.combine(Value::of(0, false), value.number.saturating_neg()))
}

fn binary(left: &SyntaxNode, op: &SyntaxNode, right: &SyntaxNode) -> Option<Value> {
    if left.kind != EXPRESSION || right.kind != EXPRESSION {
        return None;
    }
    let (a, b) = (evaluate(left)?, evaluate(right)?);
    let result = match text(op).as_str() {
        "+" => a.number.saturating_add(b.number),
        "-" => a.number.saturating_sub(b.number),
        "*" => a.number.saturating_mul(b.number),
        _ => return None,
    };
    Some(a.combine(b, result))
}

fn literal(written: &str) -> Option<Value> {
    let digits = written.replace('_', "");
    let is_long = digits.ends_with(['L', 'l']);
    let number = if is_long {
        &digits[..digits.len() - 1]
    } else {
        digits.as_str()
    };
    let decimal = !number.is_empty() && number.chars().all(|c| c.is_ascii_digit());
    (decimal && !(number.len() > 1 && number.starts_with('0')))
        .then(|| number.parse().ok().map(|n| Value::of(n, is_long)))
        .flatten()
}

/// What `float-precision` reads.
#[must_use]
pub fn float_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type, FactKind::Constant])
}

const FLOAT_OPERATORS: [&str; 10] = ["+", "-", "*", "/", "%", "+=", "-=", "*=", "/=", "%="];
const SCOPES: [&str; 2] = ["methodDeclaration", "constructorDeclaration"];
const TYPE_KINDS: [&str; 4] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
];
const BODIES: [&str; 3] = ["methodBody", "constructorBody", "block"];

/// Single-precision arithmetic outside code that is about floats.
pub fn float_precision() -> crate::domain::checks::finder_checks::TypedFind {
    Box::new(|root, types| {
        let header = all_descendants(root)
            .into_iter()
            .find(|n| n.kind == "packageDeclaration")
            .map(text)
            .unwrap_or_default();
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| single_precision(visit.node, types) && !float_named(&header, visit))
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn single_precision(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    matches!(node.children.as_slice(), [_, op, _] if FLOAT_OPERATORS.contains(&text(op).as_str()))
        && types.constant(&node.span).is_none()
        && types
            .type_of(&node.span)
            .is_some_and(|t| t.primitive && t.array_depth == 0 && t.name == "float")
}

fn identifier(declaration: &SyntaxNode) -> String {
    declaration
        .children
        .iter()
        .find(|c| c.kind == "identifier")
        .map(text)
        .unwrap_or_default()
}

fn float_named(header: &str, visit: &ward_analysis_engine::domain::check::Visit<'_>) -> bool {
    let mut name = header.to_owned();
    let mut signature = String::new();
    for outer in &visit.ancestors {
        if TYPE_KINDS.contains(&outer.kind.as_str()) {
            name.push_str(&identifier(outer));
        } else if SCOPES.contains(&outer.kind.as_str()) {
            name.push_str(&identifier(outer));
            outer
                .children
                .iter()
                .filter(|part| part.kind != "identifier")
                .take_while(|part| !BODIES.contains(&part.kind.as_str()))
                .for_each(|part| signature.push_str(&text(part)));
        }
    }
    name.to_lowercase().contains("float") || signature.contains("Float")
}

/// What `lossy-primitive-compare` reads.
#[must_use]
pub fn lossy_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

/// `Float.compare` or `Double.compare` given an integer type that the float cannot hold exactly.
pub fn lossy_primitive_compare() -> TypedHitFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter_map(|visit| {
                let lossy = lossy_argument(visit.node, types)?;
                Some(Hit::with(visit.node.span, lossy))
            })
            .collect()
    })
}

fn lossy_argument(call: &SyntaxNode, types: &UnitTypeFacts) -> Option<String> {
    let target = types.call_target(&call.span).filter(|t| t.name == "compare")?;
    let lossy: &[&str] = match target.declaring_type.as_ref()?.name.as_str() {
        "java.lang.Float" => &["int", "long"],
        "java.lang.Double" => &["long"],
        _ => return None,
    };
    call_arguments(call)
        .into_iter()
        .filter_map(|argument| types.type_of(&argument.span))
        .find(|t| t.array_depth == 0 && lossy.contains(&t.name.as_str()))
        .map(|t| t.name.clone())
}

/// What `nonnegative-size-comparison` reads.
#[must_use]
pub fn size_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type, FactKind::Members])
}

/// What a `nonnegative-size-comparison` rule names.
pub struct Sizes {
    /// The sized types, such as `java.util.Collection`.
    pub types: BTreeSet<String>,
    /// The comparisons that are reported, such as `size<0`.
    pub comparisons: BTreeSet<String>,
    /// Whether `array.length` counts as a size.
    pub array_length: bool,
}

fn comparison_operator(kind: &str) -> Option<&'static str> {
    match kind {
        "'>='" => Some(">="),
        "'<'" => Some("<"),
        "'>'" => Some(">"),
        "'<='" => Some("<="),
        _ => None,
    }
}

/// A size or length compared with zero in a way that is always or never true.
pub fn nonnegative_size_comparison(rule: Sizes) -> TypedHitFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|comparison| reported(&rule, comparison, types))
            .map(|comparison| Hit::with(comparison.span, text(comparison)))
            .collect()
    })
}

fn reported(rule: &Sizes, comparison: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let [left, op, right] = comparison.children.as_slice() else {
        return false;
    };
    let Some(operator) = comparison_operator(&op.kind) else {
        return false;
    };
    let size = if text(right) == "0" && rule.comparisons.contains(&format!("size{operator}0")) {
        left
    } else if text(left) == "0" && rule.comparisons.contains(&format!("0{operator}size")) {
        right
    } else {
        return false;
    };
    is_size(rule, size, types)
}

fn is_size(rule: &Sizes, operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let [receiver, dot, member] = operand.children.as_slice() else {
        return false;
    };
    if operand.kind != EXPRESSION || receiver.kind != EXPRESSION || dot.kind != "'.'" {
        return false;
    }
    if member.kind == "identifier" {
        return rule.array_length
            && text(member) == "length"
            && types.type_of(&receiver.span).is_some_and(|t| t.array_depth > 0);
    }
    member.kind == "methodCall" && is_size_call(member) && is_sized(rule, receiver, types)
}

fn is_size_call(call: &SyntaxNode) -> bool {
    match call.children.as_slice() {
        [name, arguments] => {
            name.kind == "identifier"
                && matches!(text(name).as_str(), "size" | "length")
                && arguments.kind == "arguments"
                && arguments.children.len() == 2
        }
        _ => false,
    }
}

fn is_sized(rule: &Sizes, receiver: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let named = |t: &TypeRef| rule.types.contains(&t.name);
    types
        .type_of(&receiver.span)
        .filter(|t| t.array_depth == 0 && !t.primitive)
        .is_some_and(|t| {
            named(t)
                || types
                    .members_of(&receiver.span)
                    .is_some_and(|m| m.ancestors.iter().any(named))
        })
}

const RANGES: [(&str, i64, i64); 3] = [
    ("byte", -128, 127),
    ("short", -32768, 32767),
    ("char", 0, 65535),
];

/// What `type-range-condition` reads.
#[must_use]
pub fn range_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

fn mirror(kind: &str) -> Option<&'static str> {
    match kind {
        "'<'" => Some("'>'"),
        "'>'" => Some("'<'"),
        "'<='" => Some("'>='"),
        "'>='" => Some("'<='"),
        "'=='" => Some("'=='"),
        "'!='" => Some("'!='"),
        _ => None,
    }
}

/// A comparison of a `byte`, `short` or `char` with a constant outside its range.
pub fn type_range_condition() -> TypedHitFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter_map(|visit| {
                let named = decided(visit.node, types)?;
                Some(Hit::with(visit.node.span, named))
            })
            .collect()
    })
}

fn decided(comparison: &SyntaxNode, types: &UnitTypeFacts) -> Option<String> {
    let [left, op, right] = comparison.children.as_slice() else {
        return None;
    };
    let swapped = mirror(&op.kind)?;
    ranged(left, right, &op.kind, types).or_else(|| ranged(right, left, swapped, types))
}

fn ranged(variable: &SyntaxNode, literal: &SyntaxNode, op: &str, types: &UnitTypeFacts) -> Option<String> {
    let written = text(literal);
    let digits = written.strip_prefix('-').unwrap_or(&written);
    if !(1..=MAX_INT_DIGITS).contains(&digits.len()) || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let ty = types
        .type_of(&variable.span)
        .filter(|t| t.primitive && t.array_depth == 0)?;
    let (_, low, high) = RANGES.iter().find(|(name, _, _)| *name == ty.name)?;
    let value: i64 = written.parse().ok()?;
    outside(*low, *high, op, value).then(|| ty.name.clone())
}

fn outside(low: i64, high: i64, op: &str, value: i64) -> bool {
    match op {
        "'<'" => high < value || low >= value,
        "'<='" => high <= value || low > value,
        "'>'" => low > value || high <= value,
        "'>='" => low >= value || high < value,
        _ => value < low || value > high,
    }
}
