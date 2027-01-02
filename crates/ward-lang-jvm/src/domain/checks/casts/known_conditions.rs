//! What the tests around a place prove: the conditions that hold, or fail, whenever control reaches
//! it, read from the statements and operators that enclose it and the statements before it.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::type_compat::{EXPRESSION, receiver_of};
use crate::domain::checks::call_readers::invoked_name;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const BLOCK_STATEMENT: &str = "blockStatement";
const STATEMENT: &str = "statement";
const CONDITION: usize = 2;
const BRANCH: usize = 4;
const OTHERWISE: usize = 6;
const EXITS: [&str; 5] = ["return", "throw", "break", "continue", "yield"];
/// Calls that return only when their argument is true.
const DEMANDS_TRUE: [&str; 5] = ["assertTrue", "assumeTrue", "isTrue", "checkArgument", "checkState"];
/// Calls that return only when their argument is false.
const DEMANDS_FALSE: [&str; 3] = ["assertFalse", "assumeFalse", "isFalse"];

/// A condition with no `!`, `&&` or `||` left to take apart, and whether it is true.
pub(super) type Known<'a> = (&'a SyntaxNode, bool);

/// The children of a node, comments left out.
pub(super) fn parts(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children.iter().filter(|child| child.kind != "comment").collect()
}

/// The expression inside any parentheses.
pub(super) fn bare(expression: &SyntaxNode) -> &SyntaxNode {
    let inner = match parts(expression).as_slice() {
        [primary] if primary.kind == "primary" => kid(primary, EXPRESSION),
        _ => None,
    };
    inner.map_or(expression, bare)
}

/// What holds at the last node of `path`, whose nodes are each a child of the one before.
pub(super) fn known_at<'a>(path: &[&'a SyntaxNode]) -> Vec<Known<'a>> {
    let mut known = Vec::new();
    for pair in path.windows(2) {
        let (parent, child) = (pair[0], pair[1]);
        match parent.kind.as_str() {
            STATEMENT => entered(parent, child, &mut known),
            EXPRESSION => evaluated(parent, child, &mut known),
            _ if child.kind == BLOCK_STATEMENT => {
                for before in earlier(parent, child) {
                    passed(before, &mut known);
                }
            }
            _ => {}
        }
    }
    known
}

/// The statements of a block before `child`, first to last.
pub(super) fn earlier<'a>(block: &'a SyntaxNode, child: &SyntaxNode) -> impl DoubleEndedIterator<Item = &'a SyntaxNode> {
    let end = block.children.iter().position(|each| std::ptr::eq(each, child)).unwrap_or(0);
    block.children[..end].iter().filter(|each| each.kind == BLOCK_STATEMENT)
}

/// The parts of an `if` statement: its condition, its branch and its `else` branch.
pub(super) fn if_parts(statement: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode, Option<&SyntaxNode>)> {
    let parts = parts(statement);
    let first = parts.first().filter(|head| head.kind == "'if'");
    first.and(Some((*parts.get(CONDITION)?, *parts.get(BRANCH)?, parts.get(OTHERWISE).copied())))
}

/// The branch of an `if` or the body of a `while` was entered.
fn entered<'a>(statement: &'a SyntaxNode, child: &SyntaxNode, known: &mut Vec<Known<'a>>) {
    let parts = parts(statement);
    let guarded = parts.first().is_some_and(|head| matches!(head.kind.as_str(), "'if'" | "'while'"));
    let at = parts.iter().position(|part| std::ptr::eq(*part, child));
    if let (true, Some(at @ (BRANCH | OTHERWISE))) = (guarded, at) {
        split(parts[CONDITION], at == BRANCH, known);
    }
}

/// The right side of `&&` or `||`, or a side of `?:`, is evaluated.
fn evaluated<'a>(expression: &'a SyntaxNode, child: &SyntaxNode, known: &mut Vec<Known<'a>>) {
    let parts = parts(expression);
    let at = parts.iter().position(|part| std::ptr::eq(*part, child));
    match (parts.as_slice(), at) {
        ([left, operator, _], Some(2)) => match text(operator).as_str() {
            "&&" => split(left, true, known),
            "||" => split(left, false, known),
            _ => {}
        },
        ([condition, question, _, _, _], Some(at @ (2 | 4))) if text(question) == "?" => {
            split(condition, at == 2, known);
        }
        _ => {}
    }
}

/// Control went past a block statement.
fn passed<'a>(block_statement: &'a SyntaxNode, known: &mut Vec<Known<'a>>) {
    if let Some(statement) = kid(block_statement, STATEMENT) {
        ended(statement, known);
    }
}

fn ended<'a>(statement: &'a SyntaxNode, known: &mut Vec<Known<'a>>) {
    if let Some((condition, branch, otherwise)) = if_parts(statement) {
        if exits(branch) {
            split(condition, false, known);
            if let Some(other) = otherwise {
                ended(other, known);
            }
        } else if otherwise.is_some_and(exits) {
            split(condition, true, known);
            ended(branch, known);
        }
        return;
    }
    match parts(statement).as_slice() {
        [block] if block.kind == "block" => {
            for inner in kids(block, BLOCK_STATEMENT) {
                passed(inner, known);
            }
        }
        [head, condition, ..] if head.kind == "'assert'" => split(condition, true, known),
        [call, ..] if call.kind == EXPRESSION => demanded(call, known),
        _ => {}
    }
}

/// A call statement returned: the call itself, and what an assertion demands of its argument.
fn demanded<'a>(call: &'a SyntaxNode, known: &mut Vec<Known<'a>>) {
    known.push((call, true));
    let name = invoked_name(call);
    let truth = DEMANDS_TRUE.contains(&name.as_str());
    if !truth && !DEMANDS_FALSE.contains(&name.as_str()) {
        return;
    }
    // `assertThat(condition).isTrue()` names the condition in the receiver.
    let mut arguments = call_arguments(call);
    let subject = receiver_of(call).filter(|before| invoked_name(before) == "assertThat");
    if let (true, Some(subject)) = (arguments.is_empty(), subject) {
        arguments = call_arguments(subject);
    }
    for argument in arguments {
        split(argument, truth, known);
    }
}

/// Takes a condition apart into the conditions whose value follows from its own.
fn split<'a>(condition: &'a SyntaxNode, truth: bool, known: &mut Vec<Known<'a>>) {
    let condition = bare(condition);
    match parts(condition).as_slice() {
        [not, inner] if text(not) == "!" => split(inner, !truth, known),
        [left, operator, right] if text(operator) == if truth { "&&" } else { "||" } => {
            split(left, truth, known);
            split(right, truth, known);
        }
        _ => known.push((condition, truth)),
    }
}

/// Whether control never goes past `statement`.
fn exits(statement: &SyntaxNode) -> bool {
    if let Some((_, branch, otherwise)) = if_parts(statement) {
        return exits(branch) && otherwise.is_some_and(exits);
    }
    let Some(head) = parts(statement).first().copied() else {
        return false;
    };
    if head.kind == "block" {
        return kids(head, BLOCK_STATEMENT)
            .last()
            .and_then(|last| kid(last, STATEMENT))
            .is_some_and(exits);
    }
    EXITS.contains(&text(head).as_str())
}
