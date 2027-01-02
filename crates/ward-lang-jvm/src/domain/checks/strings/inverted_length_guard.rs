//! The `inverted-length-guard` check: `substring(n)` and `charAt(n)` in the branch of an `if` or a
//! conditional expression that runs only when the receiver is shorter than `n`. The call always
//! throws. `substring(n)` is reported for a length strictly below `n`, because it returns the empty
//! string at the length; `charAt(n)` also for a length of at most `n`. It reads receivers and
//! indexes made of names only, and skips a branch that assigns one of them.
use crate::domain::checks::strings::length_guards::{Bound, assigned, bound, plain};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";
const LENGTH_CALL: &str = ".length()";
const PARTS: usize = 3;
const CONDITIONAL_PARTS: usize = 5;
const ELSE_INDEX: usize = 6;
const THEN_INDEX: usize = 4;
const METHODS: [&str; 2] = ["methodDeclaration", "constructorDeclaration"];

/// A call that cannot succeed because its branch is guarded by an inverted length test.
pub fn inverted_length_guard() -> FindBoxed {
    Box::new(|root, _| {
        let mut spans: Vec<Span> = Vec::new();
        for visit in visits(root, &|kind| kind == "statement" || kind == EXPRESSION) {
            let method = visit
                .ancestors
                .iter()
                .rev()
                .find(|ancestor| METHODS.contains(&ancestor.kind.as_str()))
                .copied()
                .unwrap_or(root);
            for call in branches(visit.node, method) {
                if !spans.contains(&call.span) {
                    spans.push(call.span);
                }
            }
        }
        spans.into_iter().map(Hit::at).collect()
    })
}

/// The calls of a statement or expression that run only when the length is too small.
fn branches<'a>(node: &'a SyntaxNode, method: &SyntaxNode) -> Vec<&'a SyntaxNode> {
    let parts = &node.children;
    let mut calls = Vec::new();
    if parts.len() > THEN_INDEX && text(&parts[0]) == "if" {
        calls.extend(then_calls(&parts[2], &parts[THEN_INDEX], method));
        if parts.len() > ELSE_INDEX {
            calls.extend(else_calls(&parts[2], &parts[ELSE_INDEX], method));
        }
    } else if node.kind == EXPRESSION && conditional(parts) {
        calls.extend(then_calls(&parts[0], &parts[2], method));
        calls.extend(else_calls(&parts[0], &parts[THEN_INDEX], method));
    }
    calls
}

fn conditional(parts: &[SyntaxNode]) -> bool {
    parts.len() == CONDITIONAL_PARTS && text(&parts[1]) == "?"
}

fn then_calls<'a>(
    condition: &SyntaxNode,
    branch: &'a SyntaxNode,
    method: &SyntaxNode,
) -> Vec<&'a SyntaxNode> {
    conjuncts(condition)
        .into_iter()
        .filter_map(|conjunct| bound(conjunct, method))
        .filter(|found| found.in_then)
        .flat_map(|found| throwing(branch, &found))
        .collect()
}

fn else_calls<'a>(
    condition: &SyntaxNode,
    branch: &'a SyntaxNode,
    method: &SyntaxNode,
) -> Vec<&'a SyntaxNode> {
    bound(condition, method)
        .filter(|found| !found.in_then)
        .map(|found| throwing(branch, &found))
        .unwrap_or_default()
}

fn conjuncts(condition: &SyntaxNode) -> Vec<&SyntaxNode> {
    let parts = &condition.children;
    if parts.len() == PARTS && text(&parts[1]) == "&&" {
        let mut all = conjuncts(&parts[0]);
        all.extend(conjuncts(&parts[2]));
        return all;
    }
    vec![condition]
}

/// The calls in `branch` that index the receiver at the compared index.
fn throwing<'a>(branch: &'a SyntaxNode, found: &Bound) -> Vec<&'a SyntaxNode> {
    let pure = plain(&found.index.replace(LENGTH_CALL, ""));
    if !pure || assigned(branch, &names(found)) {
        return Vec::new();
    }
    std::iter::once(branch)
        .chain(all_descendants(branch))
        .filter(|node| node.kind == EXPRESSION)
        .filter(|node| indexes(node, found))
        .collect()
}

fn names(found: &Bound) -> Vec<String> {
    [&found.receiver, &found.index]
        .into_iter()
        .flat_map(|written| {
            written
                .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
        })
        .collect()
}

fn indexes(call: &SyntaxNode, found: &Bound) -> bool {
    let parts = &call.children;
    if parts.len() != PARTS || text(&parts[1]) != "." || parts[2].kind != "methodCall" {
        return false;
    }
    let invoked = &parts[2];
    let name = invoked.children.first().map(text).unwrap_or_default();
    let reaches = found.strict && name == "substring";
    (reaches || name == "charAt")
        && found.receiver == text(&parts[0])
        && argument(invoked).is_some_and(|written| written == found.index)
}

fn argument(invoked: &SyntaxNode) -> Option<String> {
    all_descendants(invoked)
        .into_iter()
        .find(|node| node.kind == "expressionList")
        .filter(|list| list.children.len() == 1)
        .map(text)
}
