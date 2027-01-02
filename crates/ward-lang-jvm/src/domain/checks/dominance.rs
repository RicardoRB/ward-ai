//! What is known where a node is reached, from the `if`, `?:`, `&&`, `||` and early exits around
//! it, and what a member writes.
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
/// The member declarations a walk up a tree stops at.
pub(super) const MEMBERS: [&str; 2] = ["classBodyDeclaration", "interfaceBodyDeclaration"];
const WRITES: [&str; 12] = [
    "=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>=",
];
const STEPS: [&str; 2] = ["++", "--"];
const LEAVES: [&str; 4] = ["return", "throw", "continue", "break"];

/// Whether a condition having a truth value establishes what is asked; it is only given the
/// conditions that are no `!`, `&&`, `||` or parentheses.
pub(super) type Establishes<'a> = &'a dyn Fn(&SyntaxNode, bool) -> bool;

/// Whether a test that dominates `node` in its member establishes what `leaf` asks.
pub(super) fn dominated(ancestors: &[&SyntaxNode], node: &SyntaxNode, leaf: Establishes<'_>) -> bool {
    let Some(start) = member_start(ancestors) else {
        return false;
    };
    let path = &ancestors[start..];
    let children = path.iter().skip(1).copied().chain([node]);
    path.iter().zip(children).any(|(parent, child)| guarded(parent, child, leaf))
}

/// Where the member that holds a node starts in its `ancestors`.
pub(super) fn member_start(ancestors: &[&SyntaxNode]) -> Option<usize> {
    ancestors
        .iter()
        .rposition(|node| MEMBERS.contains(&node.kind.as_str()))
}

/// The expressions under `node` that an assignment, `++` or `--` writes, with where.
pub(super) fn written_targets(node: &SyntaxNode) -> Vec<(&SyntaxNode, usize)> {
    all_descendants(node)
        .into_iter()
        .filter(|node| node.kind == EXPRESSION)
        .filter_map(written_by)
        .collect()
}

fn written_by(node: &SyntaxNode) -> Option<(&SyntaxNode, usize)> {
    let target = match node.children.as_slice() {
        [left, operator, _] if WRITES.contains(&text(operator).as_str()) => left,
        [one, two] if STEPS.contains(&text(one).as_str()) => two,
        [one, two] if STEPS.contains(&text(two).as_str()) => one,
        _ => return None,
    };
    Some((target, node.span.start_offset()))
}

/// Whether `parent` reaches `child` only when what `leaf` asks holds.
fn guarded(parent: &SyntaxNode, child: &SyntaxNode, leaf: Establishes<'_>) -> bool {
    let known = |condition: &SyntaxNode, truth: bool| implies(condition, truth, leaf);
    let is = |node: &SyntaxNode| node.span == child.span && node.kind == child.kind;
    if parent.kind == "block" {
        return parent
            .children
            .iter()
            .take_while(|statement| !is(statement))
            .filter_map(|statement| kid(statement, STATEMENT))
            .any(|statement| {
                early_exit(statement).is_some_and(|condition| known(condition, false))
            });
    }
    match parent.children.as_slice() {
        [first, _, condition, _, yes, otherwise @ ..] if parent.kind == STATEMENT && text(first) == "if" => {
            (is(yes) && known(condition, true)) || (otherwise.last().is_some_and(is) && known(condition, false))
        }
        [left, operator, right] if is(right) => match text(operator).as_str() {
            "&&" => known(left, true),
            "||" => known(left, false),
            _ => false,
        },
        [condition, question, yes, _, no] if text(question) == "?" => {
            (is(yes) && known(condition, true)) || (is(no) && known(condition, false))
        }
        _ => false,
    }
}

/// The condition of an `if` whose first branch always leaves.
fn early_exit(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    match statement.children.as_slice() {
        [first, _, condition, _, then, ..] if text(first) == "if" && leaves(then) => Some(condition),
        _ => None,
    }
}

/// Whether a statement ends by leaving: `return`, `throw`, `continue` or `break`.
pub(super) fn leaves(statement: &SyntaxNode) -> bool {
    let Some(first) = statement.children.first() else {
        return false;
    };
    if first.kind == "block" {
        return kids(first, "blockStatement")
            .last()
            .and_then(|last| kid(last, STATEMENT))
            .is_some_and(leaves);
    }
    LEAVES.contains(&text(first).as_str())
}

/// Whether `condition` having the value `truth` establishes what `leaf` asks.
fn implies(condition: &SyntaxNode, truth: bool, leaf: Establishes<'_>) -> bool {
    let next = |inner: &SyntaxNode, value: bool| implies(inner, value, leaf);
    match condition.children.as_slice() {
        [primary] => match primary.children.as_slice() {
            [open, inner, _] if text(open) == "(" => next(inner, truth),
            _ => leaf(condition, truth),
        },
        [not, inner] if text(not) == "!" => next(inner, !truth),
        [left, operator, right] => match text(operator).as_str() {
            // one side is enough when both are known to have the value, else either may
            "&&" if truth => next(left, true) || next(right, true),
            "||" if !truth => next(left, false) || next(right, false),
            "&&" => next(left, false) && next(right, false),
            "||" => next(left, true) && next(right, true),
            _ => leaf(condition, truth),
        },
        _ => leaf(condition, truth),
    }
}
