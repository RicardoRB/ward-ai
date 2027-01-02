//! Collections changed inside the loop that walks them.
use crate::domain::checks::node_readers::{has, called};
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

const STATEMENT: &str = "statement";

const BLOCK_STATEMENT: &str = "blockStatement";

const COLLECTIONS: [&str; 12] = [
    "java.util.Collection", "java.util.List", "java.util.ArrayList", "java.util.LinkedList", "java.util.Set",
    "java.util.HashSet", "java.util.LinkedHashSet", "java.util.TreeSet", "java.util.SortedSet", "java.util.Queue",
    "java.util.Deque", "java.util.ArrayDeque",
];

const CHANGING_CALLS: [&str; 6] = ["add", "addAll", "remove", "removeAll", "removeIf", "clear"];

const LEAVING: [&str; 3] = ["'break'", "'return'", "'throw'"];

/// What the check reads from the facts: the type of the collection a loop walks.
#[must_use]
pub fn modification_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

fn expression_statement(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    match statement.children.as_slice() {
        [call, end] if call.kind == EXPRESSION && end.kind == "';'" => Some(call),
        _ => None,
    }
}

/// The spans of the statements that are followed by a `break`, `return` or `throw` in their block.
fn before_leaving(body: &SyntaxNode) -> Vec<Span> {
    let mut spans = Vec::new();
    for block in all_descendants(body).into_iter().chain([body]).filter(|n| n.kind == "block") {
        for pair in kids(block, BLOCK_STATEMENT).windows(2) {
            let next_leaves = kid(pair[1], STATEMENT).is_some_and(|s| LEAVING.iter().any(|k| has(s, k)));
            if let (true, Some(statement)) = (next_leaves, kid(pair[0], STATEMENT)) {
                spans.push(statement.span);
            }
        }
    }
    spans
}

fn changes_collection(statement: &SyntaxNode, iterated: &str) -> bool {
    expression_statement(statement)
        .and_then(called)
        .is_some_and(|(receiver, _, name)| text(receiver) == iterated && CHANGING_CALLS.contains(&name.as_str()))
}

/// Whether every value the file gives the iterated name is a `java.util.concurrent` collection,
/// whose iterators allow changes. A local or parameter of the method hides a field of its name.
fn holds_concurrent(
    root: &SyntaxNode,
    ancestors: &[&SyntaxNode],
    iterated: &SyntaxNode,
    types: &UnitTypeFacts,
) -> bool {
    let written = text(iterated);
    let name = written.strip_prefix("this.").unwrap_or(&written);
    let method = ancestors.iter().rev().find(|a| {
        matches!(a.kind.as_str(), "methodDeclaration" | "constructorDeclaration")
    });
    let local = method.filter(|method| {
        name == written
            && all_descendants(method)
                .into_iter()
                .any(|n| n.kind == "variableDeclaratorId" && text(n) == name)
    });
    let scope = local.copied().unwrap_or(root);
    let targets = [name.to_owned(), format!("this.{name}")];
    let values: Vec<&SyntaxNode> = all_descendants(scope)
        .into_iter()
        .filter_map(|n| match n.children.as_slice() {
            [id, .., init] if n.kind == "variableDeclarator" && text(id) == name => {
                init.children.first()
            }
            [target, operator, value]
                if n.kind == EXPRESSION
                && text(operator) == "="
                && targets.contains(&text(target)) =>
            {
                Some(value)
            }
            _ => None,
        })
        .collect();
    !values.is_empty()
        && values.iter().all(|value| {
            types
                .type_of(&value.span)
                .is_some_and(|t| t.name.starts_with("java.util.concurrent."))
        })
}

/// A loop over a collection whose body adds to or removes from that same collection.
pub fn modify_collection_in_loop() -> TypedFind {
    Box::new(|root, types| {
        let mut spans = Vec::new();
        for control in visits(root, &|k| k == "enhancedForControl") {
            let [.., looped, _] = control.ancestors.as_slice() else {
                continue;
            };
            let (Some(iterated), Some(statement)) =
                (kids(control.node, EXPRESSION).last().copied(), looped.children.last())
            else {
                continue;
            };
            let name = text(iterated);
            let leaving = before_leaving(statement);
            let changes: Vec<&SyntaxNode> = all_descendants(statement)
                .into_iter()
                .chain([statement])
                .filter(|n| n.kind == STATEMENT && !leaving.contains(&n.span) && changes_collection(n, &name))
                .collect();
            if !changes.is_empty()
                && !holds_concurrent(root, control.ancestors.as_slice(), iterated, types)
                && types.type_of(&iterated.span).is_some_and(|t| COLLECTIONS.contains(&t.name.as_str()))
            {
                spans.extend(changes.into_iter().map(|n| n.span));
            }
        }
        spans
    })
}
