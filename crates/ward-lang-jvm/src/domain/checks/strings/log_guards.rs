//! Log messages built without a guard.
use crate::domain::checks::resolved_targets::{declaring_type, called_name};
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";

const LOGGERS: [&str; 3] = [
    "org.slf4j.Logger",
    "org.apache.logging.log4j.Logger",
    "java.util.logging.Logger",
];

const LEVELS: [&str; 5] = ["trace", "debug", "info", "warn", "error"];

/// Reports a logger call whose arguments concatenate and that no `if` guards.
pub fn guard_log_statement() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| {
                let call = visit.node;
                called_name(call, types).is_some_and(|name| LEVELS.contains(&name))
                    && declaring_type(call, types).is_some_and(|ty| LOGGERS.contains(&ty))
                    && concatenates(call)
                    && !visit
                        .ancestors
                        .iter()
                        .any(|node| node.children.iter().any(|c| c.kind == "'if'"))
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn concatenates(call: &SyntaxNode) -> bool {
    // shortcut: any lambda in the arguments counts as a lazy supplier
    all_descendants(call)
        .into_iter()
        .filter(|node| node.kind == "arguments")
        .map(text)
        .any(|args| args.contains('+') && !args.contains("->"))
}
