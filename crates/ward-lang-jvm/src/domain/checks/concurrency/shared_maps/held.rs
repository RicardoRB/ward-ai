//! The `java.util.concurrent.locks` locks held in a block. A lock is held after `lock()` when a later
//! statement of the block, or the `try` that the block is the body of, unlocks it in its `finally`,
//! and in the branch that `if (lock.tryLock(..))` takes when a `try` of it does; in each case up to
//! the first `unlock()` of it. Only a lock field of this file is one object for every thread.
use crate::domain::checks::jnodes::{holder_modifiers, imported, resolves};
use crate::domain::checks::jsyntax::is_assignment;
use crate::domain::checks::style_nodes::{call_arguments, call_name, call_on};
use crate::domain::checks::finder_checks::all_descendants;
use super::locks::{field_lock, named_field};
use super::names::{declared_field, type_named};
use super::{Access, Subject};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const LOCKS_PACKAGE: &str = "java.util.concurrent.locks";
const PLAIN: [&str; 2] = ["Lock", "ReentrantLock"];
const READ_WRITE: [&str; 2] = ["ReadWriteLock", "ReentrantReadWriteLock"];
const ACQUIRES: [&str; 2] = ["lock", "lockInterruptibly"];
const TRY_LOCK: &str = "tryLock";
const UNLOCK: &str = "unlock";
const STATEMENT: &str = "statement";

/// Which part of a lock is taken. Both sides of a read-write lock are one lock, but its read side
/// lets other readers in, so it guards no write.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Whole,
    Read,
    Write,
}

#[derive(PartialEq)]
struct Lock {
    id: String,
    side: Side,
}

/// A block around the place of an access.
struct Block<'v, 'a> {
    access: &'v Visit<'a>,
    /// Where the block stands among the ancestors of the access.
    at: usize,
    /// The child of the block that holds the access.
    child: usize,
}

/// The identities of the locks that the block at `at` among the ancestors of the access holds there.
pub(super) fn in_block(access: &Access<'_>, at: usize, subject: &Subject<'_>) -> Vec<String> {
    let Some(block) = block_at(&access.visit, at) else { return Vec::new() };
    let mut held = lock_statements(&block, subject);
    held.extend(tried(&block, subject));
    held.into_iter().filter(|lock| !(access.write && lock.side == Side::Read)).map(|lock| lock.id).collect()
}

fn block_at<'v, 'a>(access: &'v Visit<'a>, at: usize) -> Option<Block<'v, 'a>> {
    let inside = access.ancestors.get(at + 1)?;
    let child = access.ancestors[at].children.iter().position(|c| std::ptr::eq(c, *inside))?;
    Some(Block { access, at, child })
}

impl<'a> Block<'_, 'a> {
    fn node(&self) -> &'a SyntaxNode {
        self.access.ancestors[self.at]
    }

    /// The node `up` levels around the block.
    fn around(&self, up: usize) -> Option<&'a SyntaxNode> {
        self.at.checked_sub(up).map(|index| self.access.ancestors[index])
    }

    /// A visit of `node`, which stands below the block through `path`.
    fn visit(&self, path: &[&'a SyntaxNode], node: &'a SyntaxNode) -> Visit<'a> {
        let mut ancestors = self.access.ancestors[..=self.at].to_vec();
        ancestors.extend_from_slice(path);
        Visit { node, ancestors }
    }
}

/// The locks of the `lock()` statements before the access that a `finally` releases.
fn lock_statements(block: &Block<'_, '_>, subject: &Subject<'_>) -> Vec<Lock> {
    let children = &block.node().children;
    (0..block.child)
        .filter_map(|index| {
            let child = &children[index];
            let (statement, expression) = expression_statement(child)?;
            let lock = acquired(block, &[child, statement], expression, subject)?;
            let released = released_after(block, index, &lock, subject) || released_around(block, &lock, subject);
            (released && !unlocked_between(block, child.span.end_offset(), &lock, subject)).then_some(lock)
        })
        .collect()
}

/// The lock of `if (lock.tryLock(..))` whose branch the block is.
fn tried(block: &Block<'_, '_>, subject: &Subject<'_>) -> Option<Lock> {
    let (branch, condition) = (block.around(1)?, block.around(2)?);
    let then = condition.child(STATEMENT)?;
    if condition.child("'if'").is_none() || !std::ptr::eq(then, branch) {
        return None;
    }
    let expression = condition.child("expression")?;
    let mut ancestors = block.access.ancestors[..block.at - 1].to_vec();
    ancestors.push(expression);
    let (receiver, call) = call_on(expression)?;
    if call_name(call) != TRY_LOCK {
        return None;
    }
    let lock = lock_named(&Visit { node: receiver, ancestors }, subject)?;
    let start = block.node().span.start_offset();
    (released_after(block, 0, &lock, subject) && !unlocked_between(block, start, &lock, subject)).then_some(lock)
}

/// Whether a `try` after the statement at `index`, with the access in it or before it, releases the lock.
fn released_after(block: &Block<'_, '_>, index: usize, lock: &Lock, subject: &Subject<'_>) -> bool {
    block.node().children.iter().skip(block.child.max(index + 1)).any(|child| {
        child.child(STATEMENT).is_some_and(|statement| {
            let ancestors = block.visit(&[child, statement], statement).ancestors;
            finally_unlocks(&ancestors, lock, subject)
        })
    })
}

/// Whether the block is the body of a `try` that releases the lock.
fn released_around(block: &Block<'_, '_>, lock: &Lock, subject: &Subject<'_>) -> bool {
    let body_of_it = block.around(1).and_then(|around| around.child("block")).is_some_and(|body| std::ptr::eq(body, block.node()));
    body_of_it && finally_unlocks(&block.access.ancestors[..block.at], lock, subject)
}

/// Whether the statement, the last of `ancestors`, is a `try` whose `finally` has `lock.unlock();`.
fn finally_unlocks(ancestors: &[&SyntaxNode], lock: &Lock, subject: &Subject<'_>) -> bool {
    let Some(statement) = ancestors.last().filter(|statement| statement.child("'try'").is_some()) else { return false };
    let Some(finally) = statement.child("finallyBlock") else { return false };
    let Some(body) = finally.child("block") else { return false };
    body.children.iter().any(|child| {
        expression_statement(child).is_some_and(|(inner, expression)| {
            let mut full = ancestors.to_vec();
            full.extend([finally, body, child, inner]);
            unlocks(full, expression, lock, subject)
        })
    })
}

/// Whether the block releases the lock between `from` and the access, as written.
fn unlocked_between(block: &Block<'_, '_>, from: usize, lock: &Lock, subject: &Subject<'_>) -> bool {
    let to = block.access.node.span.start_offset();
    let outer = &block.access.ancestors[..block.at];
    visits(block.node(), &|kind| kind == "expression")
        .into_iter()
        .filter(|found| (from..to).contains(&found.node.span.start_offset()))
        .any(|found| {
            let mut ancestors = outer.to_vec();
            ancestors.extend(found.ancestors);
            unlocks(ancestors, found.node, lock, subject)
        })
}

/// Whether `expression`, a child of the last of `ancestors`, is `lock.unlock()`.
fn unlocks<'a>(mut ancestors: Vec<&'a SyntaxNode>, expression: &'a SyntaxNode, lock: &Lock, subject: &Subject<'_>) -> bool {
    ancestors.push(expression);
    call_on(expression)
        .filter(|(_, call)| call_name(call) == UNLOCK)
        .and_then(|(receiver, _)| lock_named(&Visit { node: receiver, ancestors }, subject))
        .is_some_and(|found| found == *lock)
}

/// The statement of a block child that is nothing but an expression, with the expression.
fn expression_statement(child: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    let statement = child.child(STATEMENT)?;
    let first = statement.children.first().filter(|first| first.kind == "expression")?;
    Some((statement, first))
}

/// The lock that the expression statement `expression`, reached through `path`, takes.
fn acquired<'a>(block: &Block<'_, 'a>, path: &[&'a SyntaxNode], expression: &'a SyntaxNode, subject: &Subject<'_>) -> Option<Lock> {
    let (receiver, _) = call_on(expression).filter(|(_, call)| ACQUIRES.contains(&call_name(call).as_str()))?;
    let mut full = path.to_vec();
    full.push(expression);
    lock_named(&block.visit(&full, receiver), subject)
}

/// The lock that the expression stands for: a `Lock` field, one side of a `ReadWriteLock` field, or
/// a final field given such a side.
fn lock_named(at: &Visit<'_>, subject: &Subject<'_>) -> Option<Lock> {
    if let Some((receiver, side)) = side_of(at.node) {
        let read_write = Visit { node: receiver, ancestors: at.ancestors.clone() };
        let (body, field) = named_field(&read_write)?;
        return field_of(at, body, &field, &READ_WRITE, side, subject);
    }
    let (body, field) = named_field(at)?;
    let (member, declarator) = declared_field(body, &field)?;
    match declarator.child("variableInitializer").and_then(|v| v.child("expression")).and_then(side_of) {
        Some((read_write, side)) => side_field(at, body, member, read_write, side, subject),
        None if given_a_side(body, &field) => None,
        None => field_of(at, body, &field, &PLAIN, Side::Whole, subject),
    }
}

/// The receiver and side of `x.readLock()` or `x.writeLock()`.
fn side_of(expression: &SyntaxNode) -> Option<(&SyntaxNode, Side)> {
    let (receiver, call) = call_on(expression)?;
    let side = match call_name(call).as_str() {
        "readLock" => Side::Read,
        "writeLock" => Side::Write,
        _ => return None,
    };
    call_arguments(call).is_empty().then_some((receiver, side))
}

/// The field of `body` as a lock, when it is declared one of `types` and its identity fits the map.
fn field_of(at: &Visit<'_>, body: &SyntaxNode, field: &str, types: &[&str], side: Side, subject: &Subject<'_>) -> Option<Lock> {
    let (member, _) = declared_field(body, field)?;
    let written = member.child("memberDeclaration")
        .and_then(|holder| holder.child("fieldDeclaration"))
        .and_then(|declaration| declaration.child("typeType"))
        .map(text)?;
    if !types.iter().any(|simple| is_jdk_lock(at, &written, simple)) {
        return None;
    }
    field_lock(body, field, subject).map(|id| Lock { id: format!("lock {id}"), side })
}

/// A final field whose declaration gives it one side of a `ReadWriteLock` field of its class is
/// that side; one that may get another value is no known lock.
fn side_field(
    at: &Visit<'_>,
    body: &SyntaxNode,
    member: &SyntaxNode,
    read_write: &SyntaxNode,
    side: Side,
    subject: &Subject<'_>,
) -> Option<Lock> {
    let is_final = holder_modifiers(member).iter().any(|m| m == "final");
    let written = text(read_write);
    let name = written.strip_prefix("this.").unwrap_or(&written);
    is_final.then(|| field_of(at, body, name, &READ_WRITE, side, subject)).flatten()
}

/// Whether an assignment of the class gives the field one side of a `ReadWriteLock`, which its
/// declared type does not tell apart.
fn given_a_side(body: &SyntaxNode, field: &str) -> bool {
    all_descendants(body).into_iter().filter(|node| is_assignment(node)).any(|assignment| {
        let [target, .., value] = assignment.children.as_slice() else { return false };
        let written = text(target);
        written.strip_prefix("this.").unwrap_or(&written) == field && side_of(value).is_some()
    })
}

/// Whether the written type is the lock type `simple` of the JDK, not another of that name.
fn is_jdk_lock(at: &Visit<'_>, written: &str, simple: &str) -> bool {
    let qualified = format!("{LOCKS_PACKAGE}.{simple}");
    if written == qualified {
        return true;
    }
    let Some(root) = at.ancestors.first() else { return false };
    let imports = imported(root);
    let another = imports.iter().any(|i| *i != qualified && i.ends_with(&format!(".{simple}")));
    written == simple && !another && type_named(&at.ancestors, simple).is_none() && resolves(&imports, simple, &qualified)
}
