//! Patterns compiled again on every turn of a loop.
use crate::domain::checks::jsyntax::{assignment_target, is_assignment};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

// ---- pattern-compile-in-loop ----

fn is_loop(node: &SyntaxNode) -> bool {
    node.kind == "statement"
        && node
            .children
            .first()
            .is_some_and(|first| matches!(first.kind.as_str(), "'for'" | "'while'" | "'do'"))
}

/// The names a loop declares or assigns, so a value built from one changes on each pass.
fn changing_names(looped: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(looped)
        .into_iter()
        .filter_map(|n| {
            if n.kind == "variableDeclaratorId" {
                Some(text(n))
            } else {
                is_assignment(n).then(|| assignment_target(n))
            }
        })
        .collect()
}

/// A `Pattern.compile` in a loop whose argument the loop does not change, so one compile before
/// the loop would do.
pub fn pattern_compile_in_loop() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter_map(|visit| {
                let [receiver, dot, call] = visit.node.children.as_slice() else {
                    return None;
                };
                let named = call.children.first().is_some_and(|n| text(n) == "compile");
                let on_pattern = matches!(text(receiver).as_str(), "Pattern" | "java.util.regex.Pattern");
                if dot.kind != "'.'" || call.kind != "methodCall" || !named || !on_pattern {
                    return None;
                }
                let looped = visit.ancestors.iter().rev().find(|a| is_loop(a))?;
                let changing = changing_names(looped);
                let varies = all_descendants(call)
                    .into_iter()
                    .any(|n| n.kind == "identifier" && changing.contains(&text(n)));
                (!varies).then(|| Hit::at(visit.node.span))
            })
            .collect()
    })
}
