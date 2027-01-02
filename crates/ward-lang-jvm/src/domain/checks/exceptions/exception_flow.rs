//! Exceptions thrown to be caught at once, and how a caught one is logged.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, TypedFind};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::{first_descendant, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

// ---- exception-flow ----

fn plain_name(qualified: &str) -> String {
    let trimmed = qualified.trim();
    trimmed.rsplit('.').next().unwrap_or(trimmed).to_owned()
}

/// Whether a catch clause throws, so it only cleans up and the exception goes on.
fn throws_again(clause: &SyntaxNode) -> bool {
    visits(clause, &|k| k == "statement").iter().any(|inner| {
        inner
            .node
            .children
            .first()
            .is_some_and(|first| text(first) == "throw")
    })
}

fn caught_types(try_statement: &SyntaxNode) -> BTreeSet<String> {
    kids(try_statement, "catchClause")
        .into_iter()
        .filter(|clause| !throws_again(clause))
        .flat_map(|clause| kids(clause, "catchType"))
        .flat_map(|catch_type| {
            text(catch_type)
                .split('|')
                .map(plain_name)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn thrown_type(throw: &SyntaxNode) -> String {
    first_descendant(throw, "createdName", &BTreeSet::new())
        .map(|name| plain_name(&text(name)))
        .unwrap_or_default()
}

/// A `throw new` inside a `try` whose `catch` takes the same type.
pub fn exception_flow() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "statement") {
            if !text(visit.node).starts_with("try") {
                continue;
            }
            let caught = caught_types(visit.node);
            let Some(block) = kid(visit.node, "block").filter(|_| !caught.is_empty()) else {
                continue;
            };
            hits.extend(
                visits(block, &|k| k == "statement")
                    .into_iter()
                    .filter(|inner| text(inner.node).starts_with("thrownew"))
                    .filter(|inner| caught.contains(&thrown_type(inner.node)))
                    .map(|inner| Hit::at(inner.node.span)),
            );
        }
        hits
    })
}

// ---- use-correct-exception-logging ----

/// What `use-correct-exception-logging` reads.
#[must_use]
pub fn logging_need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call])
}

/// A `Log` call that is handed only the caught exception.
pub fn use_correct_exception_logging() -> TypedFind {
    Box::new(|root, types| {
        let mut spans = Vec::new();
        for clause in visits(root, &|k| k == "catchClause") {
            let Some(caught) = kids(clause.node, "identifier").last().map(|id| text(id)) else {
                continue;
            };
            for call in visits(clause.node, &|k| k == "expression") {
                let arguments = call_arguments(call.node);
                let logs = arguments.len() == 1
                    && text(arguments[0]) == caught
                    && types.call_target(&call.node.span).is_some_and(|target| {
                        target
                            .declaring_type
                            .as_ref()
                            .is_some_and(|t| t.name == "org.apache.commons.logging.Log")
                            && target.parameters.len() == 1
                            && target.parameters[0].name == "java.lang.Object"
                    });
                if logs {
                    spans.push(call.node.span);
                }
            }
        }
        spans
    })
}
