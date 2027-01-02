//! Java checks that read the types of the operands of an expression: a non short-circuit operator
//! on booleans, a compound assignment that narrows its result, and a lock that is taken outside
//! the `try` that releases it.
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{visits, text};
use ward_analysis_engine::domain::rule::FactNeed;

/// The width of a numeric primitive type, from `byte` to `double`.
const BYTE_RANK: u8 = 1;
const SHORT_RANK: u8 = 2;
const INT_RANK: u8 = 3;
const LONG_RANK: u8 = 4;
const FLOAT_RANK: u8 = 5;
const DOUBLE_RANK: u8 = 6;

const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
const BLOCK_STATEMENT: &str = "blockStatement";

/// What the checks read from the facts: the type of each expression.
#[must_use]
pub fn operand_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

/// What the lock check reads: the type of each expression and the method each call reaches.
#[must_use]
pub fn lock_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

fn is_boolean(ty: &TypeRef) -> bool {
    ty.array_depth == 0 && matches!(ty.name.as_str(), "boolean" | "java.lang.Boolean")
}

fn type_of<'a>(types: &'a UnitTypeFacts, node: &SyntaxNode) -> Option<&'a TypeRef> {
    types.type_of(&node.span)
}

/// A `&` or `|` between two booleans, which evaluates both sides.
pub fn short_circuit_boolean() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| match e.children.as_slice() {
                [left, op, right] if matches!(op.kind.as_str(), "'&'" | "'|'") => {
                    type_of(types, left).is_some_and(is_boolean) && type_of(types, right).is_some_and(is_boolean)
                }
                _ => false,
            })
            .map(|e| e.span)
            .collect()
    })
}

const COMPOUND: [&str; 5] = ["'+='", "'-='", "'*='", "'/='", "'%='"];

/// How wide a primitive number type is; zero for anything else.
fn rank(ty: &TypeRef) -> u8 {
    if ty.array_depth > 0 || !ty.primitive {
        return 0;
    }
    match ty.name.as_str() {
        "byte" => BYTE_RANK,
        "short" | "char" => SHORT_RANK,
        "int" => INT_RANK,
        "long" => LONG_RANK,
        "float" => FLOAT_RANK,
        "double" => DOUBLE_RANK,
        _ => 0,
    }
}

/// Whether the compound assignment cuts the value back to the type of its target silently: a
/// floating point operand into an integer target, or a `long` operand into a smaller integer.
fn narrows(target: u8, operand: u8) -> bool {
    (BYTE_RANK..=LONG_RANK).contains(&target) && (operand >= FLOAT_RANK || (operand == LONG_RANK && target < LONG_RANK))
}

/// A compound assignment whose right side is wider than its target.
pub fn narrowing_compound_assignment() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| match e.children.as_slice() {
                [target, op, value] if COMPOUND.contains(&op.kind.as_str()) => {
                    let ranks = (type_of(types, target).map(rank), type_of(types, value).map(rank));
                    matches!(ranks, (Some(t), Some(v)) if narrows(t, v))
                }
                _ => false,
            })
            .map(|e| e.span)
            .collect()
    })
}

fn call_statement(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    match statement.children.as_slice() {
        [call, end] if call.kind == EXPRESSION && end.kind == "';'" => Some(call),
        _ => None,
    }
}

fn takes_lock(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&call.span).is_some_and(|target| {
        target.name == "lock"
            && target.declaring_type.as_ref().is_some_and(|t| t.name.starts_with("java.util.concurrent.locks."))
    })
}

/// Whether the first statement `call` of `block` takes the lock that the `finally` of the block's
/// own `try` releases, so nothing can leave it held.
fn released_by_own_try(block: &SyntaxNode, statements: &[&SyntaxNode], call: &SyntaxNode) -> bool {
    let Some(lock) = lock_name(call) else { return false };
    let own = |statement: &&SyntaxNode| {
        statement.children.first().is_some_and(|c| c.kind == "'try'")
            && statement.children.iter().any(|c| std::ptr::eq(c, block))
    };
    statements.iter().find(|s| own(s)).and_then(|s| kid(s, "finallyBlock")).is_some_and(|end| {
        all_descendants(end).into_iter().any(|e| {
            e.kind == EXPRESSION && text(e) == format!("{lock}.unlock()")
        })
    })
}

/// What the lock of `lock.lock()` is written as, when each evaluation gives the same one: a name,
/// or the read or write half of one.
fn lock_name(call: &SyntaxNode) -> Option<String> {
    let written = text(call.children.first()?);
    let name = ["readLock()", "writeLock()"]
        .iter()
        .find_map(|half| written.strip_suffix(half))
        .unwrap_or(&written);
    (!name.contains('(')).then_some(written.clone())
}

/// A `lock()` call that no `try` statement follows at once, so an exception in between keeps the
/// lock held. One that opens the `try` whose `finally` releases the lock is left alone.
pub fn lock_not_before_try() -> TypedFind {
    Box::new(|root, types| {
        let nodes: Vec<&SyntaxNode> = all_descendants(root).into_iter().chain([root]).collect();
        let tries: Vec<&SyntaxNode> = nodes.iter().copied().filter(|n| n.kind == STATEMENT).collect();
        let blocks = nodes.iter().copied().filter(|n| n.kind == "block");
        let mut spans = Vec::new();
        for block in blocks {
            let statements = kids(block, BLOCK_STATEMENT);
            for (index, holder) in statements.iter().enumerate() {
                let Some(call) = kid(holder, STATEMENT).and_then(call_statement).filter(|c| takes_lock(c, types)) else {
                    continue;
                };
                let tried = statements
                    .get(index + 1)
                    .and_then(|next| kid(next, STATEMENT))
                    .is_some_and(|s| s.children.first().is_some_and(|c| c.kind == "'try'"));
                if !tried && !(index == 0 && released_by_own_try(block, &tries, call)) {
                    spans.push(call.span);
                }
            }
        }
        spans
    })
}
