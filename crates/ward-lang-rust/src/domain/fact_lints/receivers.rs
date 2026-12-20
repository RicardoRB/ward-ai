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

/// The method that tests membership, by the standard type a `get` is called on.
fn membership_method(ty: &TypeRef) -> Option<&'static str> {
    match ty.name.as_str() {
        "HashMap" | "BTreeMap" => Some("contains_key"),
        "HashSet" | "BTreeSet" | "Vec" | "[]" => Some("contains"),
        array if array.starts_with("[;") => Some("contains"),
        _ => None,
    }
}

/// `receiver.get(key).is_some()` and `.is_none()`: the receiver is a standard map, set or slice,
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

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
    use ward_analysis_api::domain::port::LanguageFrontend;
    use ward_analysis_api::domain::types::UnitTypeFacts;
    use ward_frontend::infrastructure::rust::RustFrontend;

    /// The syntax nodes of `kind` in `source`, in source order.
    fn nodes(source: &str, kind: &str) -> Vec<SyntaxNode> {
        let unit = SourceUnit::new("m.rs", AnalysisLanguage::Rust, source).expect("unit");
        every(&RustFrontend.parse(&unit).tree, kind).into_iter().cloned().collect()
    }

    /// The bound a call argument is written as, for `value.min(<argument>)`.
    fn bound(argument: &str) -> Option<Bound> {
        let source = format!("fn f() {{ value.min({argument}); }}");
        let call = nodes(&source, "expression").into_iter().find_map(|node| method_call(&node).map(|m| m.arguments[0].clone()))?;
        literal_bound(&call)
    }

    #[test]
    fn a_literal_bound_is_read_with_its_sign_and_suffix() {
        assert_eq!(bound("10"), Some(Bound::Integer(10)));
        assert_eq!(bound("-5"), Some(Bound::Integer(-5)));
        assert_eq!(bound("1_000u32"), Some(Bound::Integer(1000)));
        assert_eq!(bound("0.5"), Some(Bound::Float(0.5)));
        assert_eq!(bound("-1.5f64"), Some(Bound::Float(-1.5)));
        assert_eq!(bound("1e3"), Some(Bound::Float(1000.0)));
    }

    #[test]
    fn a_bound_that_is_not_a_plain_literal_is_not_a_number() {
        assert_eq!(bound("limit"), None);
        assert_eq!(bound("lo + 1"), None);
        assert_eq!(bound("-limit"), None);
        assert_eq!(bound("i32::MAX"), None);
        assert_eq!(bound("0x10"), None);
    }

    #[test]
    fn bounds_are_in_order_when_the_lower_is_not_above_the_upper() {
        assert!(bounds_in_order(Bound::Integer(0), Bound::Integer(10)));
        assert!(bounds_in_order(Bound::Integer(4), Bound::Integer(4)));
        assert!(!bounds_in_order(Bound::Integer(10), Bound::Integer(0)));
        assert!(bounds_in_order(Bound::Float(0.0), Bound::Float(1.0)));
        assert!(!bounds_in_order(Bound::Float(1.0), Bound::Float(0.0)));
        assert!(!bounds_in_order(Bound::Integer(0), Bound::Float(1.0)));
    }

    fn verdict(source: &str, kind: &str, refine: Refine) -> Vec<Option<Verdict>> {
        let facts = UnitTypeFacts::default();
        nodes(source, kind).iter().map(|node| refine(node, &facts)).collect()
    }

    #[test]
    fn clamp_bounds_are_checked_without_facts_and_the_other_refinements_reject_without_them() {
        let clamp = verdict("fn f() { a.max(0).min(9); b.min(0).max(9); }", "expression", CLAMP_BOUNDS);
        assert!(clamp.contains(&Some(Verdict::Accept)) && clamp.contains(&Some(Verdict::Reject)));
        let lookups = verdict("fn f() { m.get(1).is_some(); }", "expression", GET_THEN_CHECK);
        assert_eq!(lookups.into_iter().flatten().collect::<Vec<_>>(), [Verdict::Reject]);
        let asserts = verdict("fn f() { assert_eq!(a, true); }", "macroInvocationSemi", BOOL_ASSERT);
        assert_eq!(asserts, [Some(Verdict::Reject)]);
        let peekable = verdict("fn f() { let it = x.peekable(); }", "letStatement", PEEKABLE_BINDING);
        assert_eq!(peekable, [Some(Verdict::Reject)]);
        let amount = verdict("fn f() { r.read(&mut b)?; }", "expressionStatement", IO_AMOUNT);
        assert_eq!(amount, [Some(Verdict::Reject)]);
        let instant = verdict("fn f() { Instant::now() - d; }", "expression", INSTANT_ELAPSED);
        assert_eq!(instant.into_iter().flatten().collect::<Vec<_>>(), [Verdict::Reject]);
    }

    #[test]
    fn a_node_that_is_not_the_shape_is_left_to_the_next_node_of_its_span() {
        assert_eq!(verdict("fn f() { x.is_some(); }", "expressionStatement", IO_AMOUNT), [None]);
        assert_eq!(verdict("fn f() { let a = 1; }", "letStatement", BOOL_ASSERT), [None]);
    }
}
