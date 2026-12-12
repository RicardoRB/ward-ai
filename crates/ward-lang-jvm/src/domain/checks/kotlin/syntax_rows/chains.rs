//! The finders that read a chain of member accesses, as `a?.b?.c` or `a.b().c()`: how many safe
//! calls it holds, how many calls stand on one line, and how its lines are wrapped.
use super::{Options, child, has_token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::RuleMatch;

const POSTFIX: &str = "postfixUnaryExpression";
const OPERATION: &str = "postfixUnaryOperation";

/// One `.` or `?.` of a chain.
struct Link {
    /// Where the access operator is.
    at: Span,
    /// Whether the operator is `?.`.
    safe: bool,
    /// Whether the operator starts a line instead of following the code before it.
    wrapped: bool,
    /// Whether a call follows the operator.
    call: bool,
}

/// The chains of a tree: each top node of a run of member accesses, with its links in source order.
fn chains(root: &SyntaxNode) -> Vec<Vec<Link>> {
    visits(root, &|kind| kind == POSTFIX)
        .into_iter()
        .filter(|visit| visit.parent().is_none_or(|parent| parent.kind != OPERATION))
        .map(|visit| {
            let mut links = Vec::new();
            collect(visit.node, &mut links);
            links
        })
        .filter(|links| !links.is_empty())
        .collect()
}

fn collect(node: &SyntaxNode, links: &mut Vec<Link>) {
    for (index, operation) in node.children.iter().enumerate().skip(1) {
        let mut parts = operation.children.iter().filter(|c| c.kind != "NL");
        let Some(access) = parts.next().filter(|c| c.kind == "memberAccessOperator") else {
            continue;
        };
        let next = parts.next().filter(|c| c.kind == POSTFIX);
        links.push(Link {
            at: access.span,
            safe: has_token(access, "?"),
            wrapped: access.span.start_line() > node.children[index - 1].span.end_line(),
            call: next.is_some_and(is_call),
        });
        if let Some(next) = next {
            collect(next, links);
        }
    }
}

fn is_call(node: &SyntaxNode) -> bool {
    node.children
        .iter()
        .any(|c| c.kind == OPERATION && child(c, "callSuffix").is_some())
}

/// A chain of more than `max` safe calls, which a single `?.run { }` can replace.
#[must_use]
pub fn replace_safe_call_chain_with_run(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    chains(root)
        .iter()
        .filter(|links| links.iter().filter(|l| l.safe).count() > options.max)
        .map(|links| RuleMatch::at(links[0].at, options.say(&links.iter().filter(|l| l.safe).count().to_string())))
        .collect()
}

/// A line that holds more than `max` calls of one chain, counted from the access operators that
/// stand on it.
#[must_use]
pub fn max_chained_calls_on_same_line(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let mut found = Vec::new();
    for links in chains(root) {
        let mut line = 0;
        let mut count = 0;
        for link in links.iter().filter(|l| l.call) {
            count = if link.at.start_line() == line { count + 1 } else { 1 };
            line = link.at.start_line();
            if count == options.max + 1 {
                found.push(RuleMatch::at(link.at, options.say(&count.to_string())));
            }
        }
    }
    found
}

/// A member access that follows its predecessor on the same line after an earlier access of the
/// same chain was wrapped to a line of its own.
#[must_use]
pub fn cascading_call_wrapping(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    chains(root)
        .iter()
        .flat_map(|links| {
            let first_wrapped = links.iter().position(|l| l.wrapped);
            links.iter().skip(first_wrapped.map_or(links.len(), |at| at + 1)).filter(|l| !l.wrapped)
        })
        .map(|link| RuleMatch::at(link.at, options.say("")))
        .collect()
}
