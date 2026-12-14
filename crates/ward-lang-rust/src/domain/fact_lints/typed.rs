//! The checks that rest on the type of an expression or the target of a call.
use super::shapes::{binary, call, cast, every, method_call, unwrapped};
use super::{EXPRESSIONS, FactCheck};
use crate::domain::trees::{child, children, find, name, text};
use crate::domain::types::is_iterator;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;

const INTEGERS: [(&str, bool, u32); 10] = [
    ("u8", false, 8), ("u16", false, 16), ("u32", false, 32), ("u64", false, 64), ("u128", false, 128),
    ("i8", true, 8), ("i16", true, 16), ("i32", true, 32), ("i64", true, 64), ("i128", true, 128),
];

fn width(name: &str) -> Option<(bool, u32)> {
    INTEGERS.iter().find(|(known, _, _)| *known == name).map(|(_, signed, bits)| (*signed, *bits))
}

/// The value of an integer literal such as `4`, `1_000` or `4usize`.
fn integer_value(literal: &str) -> Option<u128> {
    let digits: String = literal.chars().filter(|c| *c != '_').collect();
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    let suffix = &digits[end..];
    let known_suffix = suffix.is_empty() || suffix.starts_with(['u', 'i']);
    (end > 0 && known_suffix).then(|| digits[..end].parse().ok()).flatten()
}

/// The type of `node` with the references around it taken off.
fn looked_through<'a>(types: &'a UnitTypeFacts, node: &SyntaxNode) -> Option<&'a TypeRef> {
    let mut current = types.type_of(&node.span)?;
    while matches!(current.name.as_str(), "&" | "&mut") {
        current = current.arguments.first()?;
    }
    Some(current)
}

/// `.skip(n)` or `.take(n)` on the iterator of an array with fewer than `n` elements.
#[must_use]
pub fn iter_out_of_bounds(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter(|node| {
                let Some(outer) = method_call(node).filter(|m| matches!(m.name.as_str(), "skip" | "take")) else { return false };
                let Some(wanted) = outer.arguments.first().and_then(|n| integer_value(&text(n))) else { return false };
                let Some(inner) = method_call(outer.receiver).filter(|m| matches!(m.name.as_str(), "iter" | "into_iter") && m.arguments.is_empty()) else { return false };
                let length = looked_through(types, inner.receiver).and_then(|ty| ty.name.strip_prefix("[;")?.strip_suffix(']')?.parse::<u128>().ok());
                length.is_some_and(|length| wanted > length)
            })
            .map(|node| node.span)
            .collect()
    })
}

/// `iter.by_ref().peekable().peek()`, which consumes the first element of `iter`.
#[must_use]
pub fn by_ref_peekable_peek(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter(|node| {
                let Some(peek) = method_call(node).filter(|m| m.name == "peek" && m.arguments.is_empty()) else { return false };
                let Some(peekable) = method_call(peek.receiver).filter(|m| m.name == "peekable" && m.arguments.is_empty()) else { return false };
                let Some(by_ref) = method_call(peekable.receiver).filter(|m| m.name == "by_ref" && m.arguments.is_empty()) else { return false };
                looked_through(types, by_ref.receiver).is_some_and(|ty| is_iterator(&ty.name))
            })
            .map(|node| node.span)
            .collect()
    })
}

fn is_mut_borrow(argument: &SyntaxNode) -> bool {
    matches!(argument.children.as_slice(), [amp, keyword, ..] if amp.kind == "'&'" && keyword.kind == "'mut'")
}

/// The arguments of a call or a method call.
fn arguments_of(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    call(node).map(|c| c.arguments).or_else(|| method_call(node).map(|m| m.arguments)).unwrap_or_default()
}

/// A `&mut` borrow passed where the callee takes a shared reference.
#[must_use]
pub fn unnecessary_mut_passed(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        let mut found = Vec::new();
        for node in every(root, "expression") {
            let Some(target) = types.call_target(&node.span) else { continue };
            for (position, argument) in arguments_of(node).into_iter().enumerate() {
                let shared = target.parameters.get(position).is_some_and(|parameter| parameter.name == "&");
                if shared && is_mut_borrow(argument) {
                    found.push(argument.span);
                }
            }
        }
        found
    })
}

/// The expression a `let _ = value;` statement binds to nothing.
fn dropped_value(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let pattern = child(statement, "patternNoTopAlt")?;
    (text(pattern) == "_").then(|| children(statement, "expression").last()).flatten()
}

fn let_underscore(root: &SyntaxNode, types: &UnitTypeFacts, flag: &str, excluded: &str) -> Vec<Span> {
    every(root, "letStatement")
        .into_iter()
        .filter(|statement| {
            let Some(value) = dropped_value(statement) else { return false };
            let notes = types.call_target(&value.span).map(|target| &target.annotations);
            notes.is_some_and(|notes| notes.iter().any(|n| n == flag) && !notes.iter().any(|n| n == excluded))
        })
        .map(|statement| statement.span)
        .collect()
}

/// `let _ = call();` where the call is of an `async` function, so the future is dropped unpolled.
#[must_use]
pub fn let_underscore_future(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| let_underscore(root, types, "async", ""))
}

/// `let _ = call();` where the call returns a value that must be used.
#[must_use]
pub fn let_underscore_must_use(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| let_underscore(root, types, "must_use", "async"))
}

/// `u32::BITS - x.leading_zeros()` where `x` is an integer of another type than the one named.
#[must_use]
pub fn mismatched_bit_width_type(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter(|node| {
                let Some((left, operator, right)) = binary(node) else { return false };
                let names: Vec<String> = every(left, "pathExprSegment").into_iter().filter_map(|s| find(s, "identifier")).map(name).collect();
                let [owner, constant] = names.as_slice() else { return false };
                let Some(count) = method_call(right).filter(|m| m.name == "leading_zeros" && m.arguments.is_empty()) else { return false };
                let operand = looked_through(types, count.receiver);
                operator == "-" && constant == "BITS" && width(owner).is_some() && operand.is_some_and(|ty| width(&ty.name).is_some() && ty.name != *owner)
            })
            .map(|node| node.span)
            .collect()
    })
}

const COMPARISONS: [&str; 6] = ["<", "<=", ">", ">=", "==", "!="];

/// The largest value of an integer type of `bits` bits.
fn largest(signed: bool, bits: u32) -> u128 {
    let usable = if signed { bits - 1 } else { bits };
    if usable >= 128 { u128::MAX } else { (1_u128 << usable) - 1 }
}

/// Whether every value of `from` fits in `to`.
fn widens(from: (bool, u32), to: (bool, u32)) -> bool {
    from.1 < to.1 && (!from.0 || to.0)
}

/// The smaller integer type of a cast that widens, and the type it is cast to.
fn widened_cast(types: &UnitTypeFacts, side: &SyntaxNode) -> Option<(bool, u32)> {
    let (operand, _) = cast(unwrapped(side))?;
    let from = width(&looked_through(types, operand)?.name)?;
    let to = width(&types.type_of(&unwrapped(side).span)?.name)?;
    widens(from, to).then_some(from)
}

/// A comparison of a widened integer with a constant that no value of the smaller type reaches.
#[must_use]
pub fn invalid_upcast_comparisons(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter(|node| {
                let Some((left, operator, right)) = binary(node) else { return false };
                if !COMPARISONS.contains(&operator.as_str()) {
                    return false;
                }
                [(left, right), (right, left)].into_iter().any(|(casted, constant)| {
                    let value = integer_value(&text(unwrapped(constant)));
                    let small = widened_cast(types, casted);
                    value.zip(small).is_some_and(|(value, (signed, bits))| value > largest(signed, bits))
                })
            })
            .map(|node| node.span)
            .collect()
    })
}

/// Whether a value of the type is an array, a tuple or a struct, which a volatile access does not define.
fn composite(ty: &TypeRef) -> bool {
    ty.name.starts_with("[;") || ty.name == "[]" || ty.name == "(,)"
}

fn composite_expression(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
    let facts = types.at(&node.span);
    facts.annotations.iter().any(|n| n == "kind:struct") || facts.ty.as_ref().is_some_and(composite)
}

/// A volatile read or write of an array, a tuple or a struct.
#[must_use]
pub fn volatile_composites(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter(|node| volatile_access(node, types))
            .map(|node| node.span)
            .collect()
    })
}

/// The function named by the last segment of a callee, with the arguments of the call.
fn path_call(node: &SyntaxNode) -> Option<(String, Vec<&SyntaxNode>)> {
    let c = call(node)?;
    let last = every(c.callee, "pathExprSegment").into_iter().next_back()?;
    Some((name(find(last, "identifier")?), c.arguments))
}

fn volatile_access(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (function, arguments, receiver) = match (path_call(node), method_call(node)) {
        (Some((function, arguments)), _) => (function, arguments, None),
        (None, Some(m)) => (m.name, m.arguments, Some(m.receiver)),
        (None, None) => return false,
    };
    let pointer = receiver.or(arguments.first().copied());
    let pointee = |pointer: &SyntaxNode| types.type_of(&pointer.span).filter(|ty| matches!(ty.name.as_str(), "*const" | "*mut")).and_then(|ty| ty.arguments.first()).is_some_and(composite);
    match function.as_str() {
        "write_volatile" => arguments.last().is_some_and(|value| composite_expression(types, value)) || pointer.is_some_and(pointee),
        "read_volatile" => pointer.is_some_and(pointee),
        _ => false,
    }
}

fn is_container_of_any(ty: &TypeRef) -> bool {
    matches!(ty.name.as_str(), "Box" | "Rc" | "Arc") && ty.arguments.first().is_some_and(|inner| inner.name == "dyn Any")
}

fn is_reference_to_any(ty: &TypeRef) -> bool {
    ty.name == "&" && ty.arguments.first().is_some_and(|inner| inner.name == "dyn Any")
}

/// `&container` where the container holds a `dyn Any`: the reference is to the container.
fn borrows_container(types: &UnitTypeFacts, argument: &SyntaxNode) -> bool {
    let mut parts = argument.children.iter();
    let borrow = parts.next().is_some_and(|c| c.kind == "'&'");
    let inner = parts.find(|c| c.kind == "expression");
    borrow && inner.and_then(|inner| types.type_of(&inner.span)).is_some_and(is_container_of_any)
}

/// A `Box<dyn Any>` borrowed where a `&dyn Any` is wanted, which makes the box the `Any`.
#[must_use]
pub fn coerce_container_to_any(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["expression", "pathExpression", "type_"], |root, types| {
        let annotated = every(root, "letStatement").into_iter().filter_map(|statement| {
            let annotation = child(statement, "type_").and_then(|ty| types.type_of(&ty.span))?;
            let value = children(statement, "expression").last()?;
            (is_reference_to_any(annotation) && borrows_container(types, value)).then_some(value.span)
        });
        let passed = every(root, "expression").into_iter().flat_map(|node| {
            let target = types.call_target(&node.span);
            let arguments = arguments_of(node);
            arguments.into_iter().enumerate().filter_map(move |(position, argument)| {
                let wanted = target?.parameters.get(position).is_some_and(is_reference_to_any);
                (wanted && borrows_container(types, argument)).then_some(argument.span)
            })
        });
        annotated.chain(passed).collect()
    })
}

/// An argument that is a unit value: a block that ends in a statement or a call that returns `()`.
fn is_unit_argument(types: &UnitTypeFacts, argument: &SyntaxNode) -> bool {
    if let Some(block) = find(argument, "blockExpression").filter(|_| argument.children.iter().all(|c| matches!(c.kind.as_str(), "expressionWithBlock"))) {
        return child(block, "statements").is_none_or(|statements| child(statements, "expression").is_none());
    }
    call(argument).is_some() && types.type_of(&argument.span).is_some_and(|ty| ty.name == "()")
}

/// A unit value passed to a function of the project that takes a value there.
#[must_use]
pub fn unit_arg(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        let mut found = Vec::new();
        for node in every(root, "expression") {
            let Some(target) = types.call_target(&node.span) else { continue };
            for (position, argument) in arguments_of(node).into_iter().enumerate() {
                let expects_unit = target.parameters.get(position).is_some_and(|p| p.name == "()");
                if !expects_unit && is_unit_argument(types, argument) {
                    found.push(argument.span);
                }
            }
        }
        found
    })
}

/// `assert!(v.is_empty())` or `assert!(!v.is_empty())` with no message, on a string, slice, array or `Vec`.
#[must_use]
pub fn assert_is_empty(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        let invocations = every(root, "macroInvocationSemi").into_iter().chain(every(root, "macroInvocation"));
        invocations
            .filter(|node| {
                if !find(node, "identifier").map(name).is_some_and(|n| n == "assert" || n == "debug_assert") {
                    return false;
                }
                let arguments: Vec<&SyntaxNode> = children(node, "expression").collect();
                let [condition] = arguments.as_slice() else { return false };
                let tested = condition.children.iter().find(|c| c.kind == "expression").filter(|_| condition.children.first().is_some_and(|c| c.kind == "'!'")).unwrap_or(condition);
                let Some(empty) = method_call(tested).filter(|m| m.name == "is_empty" && m.arguments.is_empty()) else { return false };
                looked_through(types, empty.receiver).is_some_and(|ty| matches!(ty.name.as_str(), "Vec" | "String" | "str" | "[]") || ty.name.starts_with("[;"))
            })
            .map(|node| node.span)
            .collect()
    })
}

/// Whether `name` is written as a word in `text`.
fn mentions(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back().is_none_or(|c| !word(c));
        let after = text[at + name.len()..].chars().next().is_none_or(|c| !word(c));
        before && after
    })
}

/// The guard a `let` binds from `lock().unwrap()`, `read().unwrap()` or `write().expect(..)` on a `Mutex` or `RwLock`.
fn guard_name(statement: &SyntaxNode, types: &UnitTypeFacts) -> Option<String> {
    let binding = child(statement, "patternNoTopAlt").filter(|pattern| every(pattern, "identifierPattern").len() == 1)?;
    let identifier = find(binding, "identifier").map(name).filter(|n| !n.starts_with('_') && text(binding).trim_start_matches("mut") == *n)?;
    let value = children(statement, "expression").last()?;
    let unwrapped_value = method_call(value).filter(|m| matches!(m.name.as_str(), "unwrap" | "expect"))?;
    let acquire = method_call(unwrapped_value.receiver).filter(|m| matches!(m.name.as_str(), "lock" | "read" | "write") && m.arguments.is_empty())?;
    looked_through(types, acquire.receiver).filter(|ty| matches!(ty.name.as_str(), "Mutex" | "RwLock"))?;
    Some(identifier)
}

/// A lock guard that is last used before the end of its block, so the lock is held for statements that do not need it.
#[must_use]
pub fn significant_drop_tightening(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        let mut found = Vec::new();
        for statements in every(root, "statements") {
            let items: Vec<&SyntaxNode> = statements.children.iter().collect();
            for (at, item) in items.iter().enumerate() {
                let Some(guard) = child(item, "letStatement").and_then(|statement| guard_name(statement, types)) else { continue };
                let uses: Vec<usize> = (at + 1..items.len()).filter(|later| mentions(&text(items[*later]), &guard)).collect();
                if uses.last().is_some_and(|last| *last + 1 < items.len()) {
                    found.push(item.span);
                }
            }
        }
        found
    })
}
