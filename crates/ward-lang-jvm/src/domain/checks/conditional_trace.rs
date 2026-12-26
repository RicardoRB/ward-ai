//! A `printStackTrace` behind a condition, in a catch block that handles the error whatever the
//! condition says: the trace is extra output for debugging, not what becomes of the error.
use super::jnodes::kid;
use super::jsyntax::is_assignment;
use super::support::all_descendants;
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
