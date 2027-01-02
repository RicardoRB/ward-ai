//! The finders that read how code is laid out: braces around bodies and comments after code.
use super::{Options, child, is_wrapper};
use crate::domain::checks::kotlin::source_tokens::{is_comment, text_of, tokens};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// How many enclosing nodes are read to find what owns a statement.
const OWNER_DEPTH: usize = 3;

const LOOPS: [&str; 3] = ["forExpression", "whileExpression", "doWhileExpression"];

/// A loop, or an `if` used as a statement, with a body that is not a block.
#[must_use]
pub fn need_braces(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let wanted = |kind: &str| LOOPS.contains(&kind) || kind == "ifExpression";
    visits(root, &wanted)
        .into_iter()
        .filter(|visit| {
            if visit.node.kind == "ifExpression" {
                is_statement(visit) && !value_position(visit) && !branches_braced(visit.node)
            } else {
                child(visit.node, "controlStructureBody").is_some_and(|body| !is_block(body))
            }
        })
        .map(|visit| RuleMatch::at(visit.node.span, options.say("")))
        .collect()
}

fn is_block(body: &SyntaxNode) -> bool {
    child(body, "block").is_some()
}

/// Whether every branch of `branch` and of the `else if` chain after it is a block.
fn branches_braced(branch: &SyntaxNode) -> bool {
    let bodies: Vec<_> = branch.children.iter().filter(|c| c.kind == "controlStructureBody").collect();
    bodies.iter().all(|body| is_block(body) || else_if(body).is_some_and(branches_braced))
}

fn else_if(body: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut current = body;
    while current.kind != "ifExpression" {
        if current.children.len() != 1 {
            return None;
        }
        current = &current.children[0];
    }
    Some(current)
}

/// Whether the node is a whole statement: only wrappers lie between it and a `statement`.
fn is_statement(visit: &Visit) -> bool {
    visit
        .ancestors
        .iter()
        .rev()
        .find(|a| !is_wrapper(a))
        .is_some_and(|a| a.kind == "statement")
}

/// Whether the statement may give the value of a lambda or of a block: the last one of its list,
/// unless the list is the body of a function or of a loop.
fn value_position(visit: &Visit) -> bool {
    let chain = &visit.ancestors;
    let Some(at) = chain.iter().rposition(|a| a.kind == "statements") else {
        return false;
    };
    let last = chain[at].children.iter().rev().find(|c| c.kind == "statement");
    let ends_list = chain.get(at + 1).zip(last).is_some_and(|(own, last)| std::ptr::eq(*own, last));
    let owners: Vec<_> = chain[..at].iter().rev().take(OWNER_DEPTH).map(|n| n.kind.as_str()).collect();
    let statement_body = match owners.as_slice() {
        ["block", "functionBody", ..] | ["block", "anonymousInitializer", ..] => true,
        ["block", "controlStructureBody", kind, ..] => LOOPS.contains(kind),
        _ => false,
    };
    ends_list && !statement_body
}

/// A comment that starts on the line where code ends, with no code after it on the line where the
/// comment ends.
#[must_use]
pub fn trailing_comment(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let mut found: Vec<&SyntaxNode> = Vec::new();
    let mut code_line = 0;
    // The comments that follow code and have nothing but comments after them so far.
    let mut waiting: Vec<&SyntaxNode> = Vec::new();
    let written = tokens(root)
        .into_iter()
        .filter(|t| t.kind != "EOF" && !["", "}", ";"].contains(&text_of(t).trim()));
    for token in written {
        if is_comment(token) {
            if token.span.start_line() == code_line {
                waiting.push(token);
            }
        } else {
            waiting.retain(|c| c.span.end_line() != token.span.start_line());
            found.append(&mut waiting);
            code_line = token.span.end_line();
        }
    }
    found.append(&mut waiting);
    found.into_iter().map(|c| RuleMatch::at(c.span, options.say(""))).collect()
}
