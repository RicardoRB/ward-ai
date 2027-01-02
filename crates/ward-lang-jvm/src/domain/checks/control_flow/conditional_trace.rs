//! A `printStackTrace` in a catch block that handles the error itself: it rethrows on every way out,
//! or the call is behind a condition and the block handles the error whatever the condition says.
//! The trace is extra output, not what becomes of the error.
use crate::domain::checks::control_flow::branches::drops_the_caught;
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::jsyntax::is_assignment;
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

const CATCH: &str = "catchClause";
const STATEMENT: &str = "statement";
const EXITS: [&str; 4] = ["'return'", "'throw'", "'break'", "'continue'"];
const PRINT: &str = "printStackTrace";

/// Whether the call of `visit` sits in an `if` of its catch block and the block also handles the
/// error outside that `if`.
#[must_use]
pub fn conditional_trace(visit: &Visit) -> bool {
    let Some(at) = visit.ancestors.iter().rposition(|node| node.kind == CATCH) else {
        return false;
    };
    let inside = &visit.ancestors[at + 1..];
    // A new exception without the caught one is no way to pass the error on.
    if visit.ancestors.first().is_some_and(|root| drops_the_caught(root, visit.ancestors[at])) {
        return false;
    }
    if !inside.iter().any(|node| node.kind == "lambdaExpression") && rethrows(visit.ancestors[at]) {
        return true;
    }
    if !inside.iter().any(|node| is_if(node)) {
        return false;
    }
    kid(visit.ancestors[at], "block").is_some_and(|block| {
        block
            .children
            .iter()
            .filter(|part| part.kind == "blockStatement")
            .filter(|part| !inside.iter().any(|node| node.span == part.span))
            .any(handles)
    })
}

/// Whether every way out of the catch block throws: its last statement is a `throw`, and nothing
/// in it returns or jumps.
fn rethrows(clause: &SyntaxNode) -> bool {
    let Some(block) = kid(clause, "block") else {
        return false;
    };
    let last = block.children.iter().rev().find(|part| part.kind == "blockStatement");
    let throws = last
        .and_then(|part| kid(part, STATEMENT))
        .is_some_and(|statement| statement.children.first().is_some_and(|c| c.kind == "'throw'"));
    let leaves = all_descendants(block)
        .into_iter()
        .any(|node| matches!(node.kind.as_str(), "'return'" | "'break'" | "'continue'"));
    throws && !leaves
}

fn is_if(node: &SyntaxNode) -> bool {
    node.kind == STATEMENT && node.children.first().is_some_and(|first| first.kind == "'if'")
}

/// Whether a statement leaves the block, assigns or calls something other than a trace print.
fn handles(statement: &SyntaxNode) -> bool {
    all_descendants(statement).into_iter().any(|node| {
        EXITS.contains(&node.kind.as_str())
            || is_assignment(node)
            || node.kind == "creator"
            || (node.kind == "methodCall"
                && kid(node, "identifier").is_some_and(|name| text(name) != PRINT))
    })
}
