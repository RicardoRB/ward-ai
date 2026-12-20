//! Whether a function body can complete normally, read from its statements. A `try` with a
//! `finally` or a `catch` joins the paths of its parts in the control-flow graph, so the graph
//! cannot say whether the code after it is reached; the completion of each part can.

use super::support::NESTED_BODIES;
use crate::domain::syntax::{all_of, first_of, parts, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The children of an `if` statement without `else`, and where its two branches sit.
const IF_WITHOUT_ELSE_PARTS: usize = 5;
const THEN_AT: usize = 4;
const ELSE_AT: usize = 6;

const STATEMENT: &str = "statement";
const BREAK: &str = "breakStatement";
const TRY: &str = "tryStatement";
const LOOP: &str = "iterationStatement";
const SWITCH: &str = "switchStatement";
const CONTAINERS: [&str; 3] = ["statementList", "sourceElements", "sourceElement"];

/// Whether `body` holds a `try`, outside the functions nested in it.
pub(super) fn has_try(body: &SyntaxNode) -> bool {
    body.kind == TRY
        || (!NESTED_BODIES.contains(&body.kind.as_str()) && body.children.iter().any(has_try))
}

/// Whether the statements of a function body can run to their end.
pub(super) fn completes(body: &SyntaxNode) -> bool {
    sequence_completes(&statements(body))
}

/// The statements of a body or block, in source order.
fn statements(container: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for part in parts(container) {
        if part.kind == STATEMENT {
            found.push(part);
        } else if CONTAINERS.contains(&part.kind.as_str()) {
            found.extend(statements(part));
        }
    }
    found
}

fn sequence_completes(statements: &[&SyntaxNode]) -> bool {
    statements
        .iter()
        .all(|statement| statement_completes(statement))
}

fn statement_completes(statement: &SyntaxNode) -> bool {
    let Some(inner) = parts(statement).first().copied() else {
        return true;
    };
    match inner.kind.as_str() {
        "returnStatement" | "throwStatement" | BREAK | "continueStatement" => false,
        "block" => sequence_completes(&statements(inner)),
        "ifStatement" => if_completes(&parts(inner)),
        TRY => try_completes(&parts(inner)),
        "labelledStatement" => labelled_completes(inner),
        LOOP => loop_completes(inner),
        SWITCH => switch_completes(&parts(inner)),
        _ => true,
    }
}

/// An `if` completes when it has no `else`, or when either branch does.
fn if_completes(inner: &[&SyntaxNode]) -> bool {
    let branches = [inner.get(THEN_AT), inner.get(ELSE_AT)];
    inner.len() <= IF_WITHOUT_ELSE_PARTS
        || branches
            .iter()
            .flatten()
            .any(|branch| statement_completes(branch))
}

/// A `try` completes when its body or its `catch` does, and its `finally` does.
fn try_completes(inner: &[&SyntaxNode]) -> bool {
    let body = first_of(inner, "block").is_none_or(|block| sequence_completes(&statements(block)));
    let catch = first_of(inner, "catchProduction").map(block_of);
    let guarded = body || catch.is_some_and(|block| sequence_completes(&block));
    let finally = first_of(inner, "finallyProduction").map(block_of);
    guarded && finally.is_none_or(|block| sequence_completes(&block))
}

/// The statements of the block a `catch` or `finally` clause holds.
fn block_of(clause: &SyntaxNode) -> Vec<&SyntaxNode> {
    first_of(&parts(clause), "block").map_or_else(Vec::new, statements)
}

/// A labelled statement completes when its statement does or a `break` can leave it.
fn labelled_completes(labelled: &SyntaxNode) -> bool {
    let inner = parts(labelled);
    inner
        .last()
        .is_none_or(|statement| statement_completes(statement) || breaks_out(statement, true))
}

/// A loop completes unless it is `while (true)` that nothing breaks out of.
fn loop_completes(iteration: &SyntaxNode) -> bool {
    let inner = parts(iteration);
    let forever = inner.first().is_some_and(|first| text(first) == "while")
        && inner
            .get(2)
            .is_some_and(|condition| text(condition) == "true");
    !forever || inner.last().is_some_and(|body| breaks_out(body, false))
}

/// A `switch` completes without a `default`, when its last clause completes, or when a `break`
/// leaves it.
fn switch_completes(inner: &[&SyntaxNode]) -> bool {
    let Some(block) = first_of(inner, "caseBlock") else {
        return true;
    };
    let clauses = clauses_of(block);
    let has_default = clauses.iter().any(|clause| clause.kind == "defaultClause");
    let last_completes = clauses
        .last()
        .is_none_or(|clause| sequence_completes(&statements(clause)));
    !has_default || last_completes || breaks_out(block, false)
}

fn clauses_of(case_block: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for part in parts(case_block) {
        if part.kind == "caseClauses" {
            found.extend(all_of(&parts(part), "caseClause"));
        } else if matches!(part.kind.as_str(), "caseClause" | "defaultClause") {
            found.push(part);
        }
    }
    found
}

/// Whether a `break` below `node` leaves it: any `break` when `labelled`, else one that is not
/// inside a nested loop or `switch`. Nested functions are skipped.
fn breaks_out(node: &SyntaxNode, labelled: bool) -> bool {
    node.children.iter().any(|child| {
        child.kind == BREAK
            || (!NESTED_BODIES.contains(&child.kind.as_str())
                && (labelled || ![LOOP, SWITCH].contains(&child.kind.as_str()))
                && breaks_out(child, labelled))
    })
}
