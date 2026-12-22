//! The refinements of the rules that suggest a method of the standard library (#1327): each reads the
//! type of the receiver or the call target and keeps a match only where the standard method is
//! the one that applies. A type the project declares, a type the analyzer cannot settle and a
//! file without facts keep nothing.
use super::refined::{Refine, Verdict};
use super::shapes::{binary, call, every, method_call, unwrapped};
use super::typed::{integer_value, looked_through};
use crate::domain::trees::{child, children, find, name, text};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, TypeRef};

/// The method that tests membership, by the standard type a `get` is called on. A slice, an array
/// or a vector takes an index in `get`, and their `contains` looks for a value, so they have none.
fn membership_method(ty: &TypeRef) -> Option<&'static str> {
    match ty.name.as_str() {
        "HashMap" | "BTreeMap" => Some("contains_key"),
        "HashSet" | "BTreeSet" => Some("contains"),
        _ => None,
    }
}

/// `receiver.get(key).is_some()` and `.is_none()`: the receiver is a standard map or set,
/// which has the method that tests membership.
pub const GET_THEN_CHECK: Refine = |node, types| {
    let check = method_call(node).filter(|m| matches!(m.name.as_str(), "is_some" | "is_none") && m.arguments.is_empty())?;
    let get = method_call(check.receiver).filter(|m| m.name == "get" && m.arguments.len() == 1)?;
    let method = looked_through(types, get.receiver).and_then(membership_method);
    Some(method.map_or(Verdict::Reject, Verdict::Name))
};

fn is_bool_literal(node: &SyntaxNode) -> bool {
    matches!(text(unwrapped(node)).as_str(), "true" | "false")
}

/// `assert_eq!(value, true)` and its kin: the other operand is a `bool`.
pub const BOOL_ASSERT: Refine = |node, types| {
    if !matches!(node.kind.as_str(), "macroInvocation" | "macroInvocationSemi") {
        return None;
    }
    let operands: Vec<&SyntaxNode> = children(node, "expression").collect();
    let [first, second, ..] = operands.as_slice() else { return None };
    let other = if is_bool_literal(second) { first } else { second };
    Some(Verdict::when(types.type_of(&other.span).is_some_and(|ty| ty.name == "bool")))
};

/// The two last names of the path a call names.
fn path_tail(callee: &SyntaxNode) -> Vec<String> {
    let names: Vec<String> = every(callee, "pathExprSegment").into_iter().filter_map(|s| find(s, "identifier")).map(name).collect();
    names.iter().rev().take(2).rev().cloned().collect()
}

/// `Instant::now() - other`: `other` is an `Instant`, so the difference is the time since it.
pub const INSTANT_ELAPSED: Refine = |node, types| {
    let (left, operator, right) = binary(node)?;
    call(left).filter(|c| c.arguments.is_empty() && path_tail(c.callee) == ["Instant", "now"])?;
    Some(Verdict::when(operator == "-" && looked_through(types, right).is_some_and(|ty| ty.name == "Instant")))
};

/// The call whose result the statement drops: `call()?`, `call().unwrap()` or `call().expect(..)`.
fn dropped_result(value: &SyntaxNode) -> Option<&SyntaxNode> {
    match value.children.as_slice() {
        [inner, question] if question.kind == "'?'" => Some(inner),
        _ => method_call(value).filter(|m| matches!(m.name.as_str(), "unwrap" | "expect")).map(|m| m.receiver),
    }
}

/// Whether the target is `io::Read::read` or `io::Write::write`, which return the number of bytes.
fn is_io_amount(target: &CallTarget) -> bool {
    let trait_note = match target.name.as_str() {
        "read" => "trait-fn:Read",
        "write" => "trait-fn:Write",
        _ => return false,
    };
    let counts = target.return_type.as_ref().and_then(|ty| ty.arguments.first()).is_some_and(|amount| amount.name == "usize");
    counts && target.annotations.iter().any(|note| note == trait_note)
}

/// `reader.read(buf)?;` and `writer.write(buf).unwrap();`: the call is `io::Read::read` or
/// `io::Write::write`, which return how many bytes were transferred.
pub const IO_AMOUNT: Refine = |node, types| {
    if node.kind != "expressionStatement" {
        return None;
    }
    let dropped = dropped_result(child(node, "expression")?)?;
    method_call(dropped).filter(|m| matches!(m.name.as_str(), "read" | "write"))?;
    Some(Verdict::when(types.call_target(&dropped.span).is_some_and(is_io_amount)))
};

/// `let it = source.peekable();`: the binding holds the `Peekable` itself, not a pin, a box or another
/// wrapper that peeks through `as_mut` or a dereference.
pub const PEEKABLE_BINDING: Refine = |node, types| {
    if node.kind != "letStatement" {
        return None;
    }
    let value = children(node, "expression").last()?;
    Some(Verdict::when(types.type_of(&value.span).is_some_and(|ty| ty.name == "Peekable")))
};

/// A number a bound is written as.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Bound {
    Integer(i128),
    Float(f64),
}

/// The literal that an expression is, with the wrappers around it taken off.
fn literal_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.children.as_slice() {
        [only] if only.kind == "literalExpression" => Some(only),
        _ if node.kind == "literalExpression" => Some(node),
        _ => None,
    }
}

/// The value of a literal bound, `4`, `-1`, `0.5`, `2u8` or `1e3`, as written.
pub(super) fn literal_bound(argument: &SyntaxNode) -> Option<Bound> {
    let value = unwrapped(argument);
    let (negative, magnitude) = match value.children.as_slice() {
        [minus, rest] if minus.kind == "'-'" => (true, unwrapped(rest)),
        _ => (false, value),
    };
    let literal = text(literal_of(magnitude)?);
    let sign = if negative { -1 } else { 1 };
    if let Some(integer) = integer_value(&literal).and_then(|n| i128::try_from(n).ok()) {
        return Some(Bound::Integer(sign * integer));
    }
    let digits: String = literal.chars().filter(|c| *c != '_').collect();
    let number = digits.trim_end_matches("f32").trim_end_matches("f64");
    number.parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| Bound::Float(if negative { -n } else { n }))
}

/// Whether `lower <= upper`, where `clamp` does not panic; false for bounds of other kinds.
pub(super) fn bounds_in_order(lower: Bound, upper: Bound) -> bool {
    match (lower, upper) {
        (Bound::Integer(low), Bound::Integer(high)) => low <= high,
        (Bound::Float(low), Bound::Float(high)) => low <= high,
        _ => false,
    }
}

/// `value.max(low).min(high)` or `value.min(high).max(low)`: both bounds are literals and `low <= high`,
/// where `clamp` is the same value and does not panic.
pub const CLAMP_BOUNDS: Refine = |node, _types| {
    let outer = method_call(node).filter(|m| matches!(m.name.as_str(), "min" | "max") && m.arguments.len() == 1)?;
    let inner = method_call(outer.receiver).filter(|m| m.name != outer.name && matches!(m.name.as_str(), "min" | "max") && m.arguments.len() == 1)?;
    let (low, high) = if outer.name == "min" { (inner.arguments[0], outer.arguments[0]) } else { (outer.arguments[0], inner.arguments[0]) };
    let ordered = literal_bound(low).zip(literal_bound(high)).is_some_and(|(low, high)| bounds_in_order(low, high));
    Some(Verdict::when(ordered))
};
