//! Entries of `entrySet()` kept after the loop moves on.
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn escaped(name: &str) -> String {
    name.chars()
        .flat_map(|c| {
            if c.is_alphanumeric() || c == '_' {
                vec![c]
            } else {
                vec!['\\', c]
            }
        })
        .collect()
}

/// An `add` of the loop variable inside a loop over `entrySet()`.
pub fn entry_set_reuse() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "statement")
            .into_iter()
            .map(|v| v.node)
            .filter(|n| n.children.first().is_some_and(|c| c.kind == "'for'"))
            .flat_map(|loop_node| {
                let inside = all_descendants(loop_node);
                let variable = inside
                    .iter()
                    .find(|n| n.kind == "variableDeclaratorId")
                    .map(|n| text(n));
                let over_entries = inside
                    .iter()
                    .any(|n| n.kind == "expression" && text(n).ends_with(".entrySet()"));
                let (Some(variable), true, Some(body)) =
                    (variable, over_entries, loop_node.children.last())
                else {
                    return Vec::new();
                };
                let add = pattern(&format!("^[\\w.]+\\.add\\({}\\)$", escaped(&variable)));
                all_descendants(body)
                    .into_iter()
                    .filter(|n| n.kind == "expression" && add.is_whole_match(&text(n)))
                    .map(|n| Hit::at(n.span))
                    .collect()
            })
            .collect()
    })
}
