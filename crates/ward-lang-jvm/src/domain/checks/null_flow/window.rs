//! The source proxy for SpotBugs' "many preceding null tests": SpotBugs counts the null-test
//! instructions in the 30 bytes of bytecode before the place that makes a value null and, with at
//! least three, reports a dereference of it as "might be infeasible". The proxy counts the null
//! tests (`== null`, `!= null`, `Objects.isNull`, `Objects.nonNull`) of any variable in the four
//! statements of the same block that come before the statement holding the source, and asks for
//! three of them.

use super::events::NullEvent;
use super::syntax::descendants;
use super::{Finding, Pattern};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::text;

const WINDOW: usize = 4;
const MANY: usize = 3;
const NULL_TESTS: [&str; 6] = [
    "==null",
    "!=null",
    "null==",
    "null!=",
    "Objects.isNull(",
    "Objects.nonNull(",
];

/// Turns a "null on some path" finding into the "might be infeasible" one when its null source
/// sits after many null tests; any other finding, or one with an unknown source, stays as is.
pub(super) fn refine(root: &SyntaxNode, finding: Finding) -> Finding {
    let candidate = matches!(
        finding.pattern,
        Pattern::NullOnSomePath | Pattern::GuaranteedDeref
    );
    if candidate
        && !finding.sources.is_empty()
        && finding.sources.iter().all(|source| many(root, *source))
    {
        return Finding {
            pattern: Pattern::NullOnSomePathMightBeInfeasible,
            ..finding
        };
    }
    finding
}

/// The earlier of two spans.
pub(super) const fn earlier(left: Span, right: Span) -> Span {
    if left.start_offset() <= right.start_offset() {
        left
    } else {
        right
    }
}

/// The expression of the last event, if there is one.
pub(super) fn last<'a>(events: &[NullEvent<'a>]) -> Option<&'a SyntaxNode> {
    events.last().and_then(|event| event.node)
}

fn many(root: &SyntaxNode, source: Span) -> bool {
    let mut innermost: Option<&SyntaxNode> = None;
    for node in descendants(root) {
        if node.kind == "block"
            && contains(node.span, source)
            && innermost.is_none_or(|known| contains(known.span, node.span))
        {
            innermost = Some(node);
        }
    }
    innermost.is_some_and(|block| count(block, source) >= MANY)
}

fn count(block: &SyntaxNode, source: Span) -> usize {
    let statements: Vec<&SyntaxNode> = block
        .children
        .iter()
        .filter(|child| child.kind == "blockStatement")
        .collect();
    let holder = statements
        .iter()
        .position(|statement| contains(statement.span, source))
        .unwrap_or(statements.len());
    statements[holder.saturating_sub(WINDOW)..holder]
        .iter()
        .map(|statement| null_tests(&text(statement)))
        .sum()
}

/// The number of null tests in `text`, matched left to right without overlap.
fn null_tests(text: &str) -> usize {
    let mut found = 0;
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        match NULL_TESTS.iter().find(|test| rest.starts_with(*test)) {
            Some(test) => {
                found += 1;
                at += test.len();
            }
            None => at += rest.chars().next().map_or(1, char::len_utf8),
        }
    }
    found
}

const fn contains(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}
