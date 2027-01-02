//! Locks tested against `null` inside their own `synchronized` block.
use crate::domain::checks::jnodes::{field_names, members_of};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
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

fn lock_of(statement: &SyntaxNode) -> String {
    let written = statement
        .children
        .iter()
        .find(|c| c.kind == "parExpression" || c.kind == "expression")
        .map(text)
        .unwrap_or_default();
    let bare = written.strip_prefix('(').map_or(written.as_str(), |rest| {
        rest.strip_suffix(')').unwrap_or(rest)
    });
    bare.strip_prefix("this.").unwrap_or(bare).to_owned()
}

fn tests_lock(statement: &SyntaxNode, fields: &[String]) -> bool {
    let lock = lock_of(statement);
    let written = text(statement);
    let quoted = escaped(&lock);
    let tail = written
        .find('{')
        .map_or(written.as_str(), |at| &written[at..]);
    fields.contains(&lock)
        && pattern(&format!(
            "(?:\\b|this\\.){quoted}[!=]=null|null[!=]=(?:this\\.)?{quoted}\\b"
        ))
        .is_match(tail)
}

/// A `synchronized` block whose lock field is tested against null.
pub fn synchronized_null_check() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .flat_map(|visit| {
                let fields: Vec<String> = members_of(visit.node)
                    .iter()
                    .filter(|m| m.node.kind == members::FIELD)
                    .flat_map(|m| field_names(m.node))
                    .collect();
                all_descendants(visit.node)
                    .into_iter()
                    .filter(|n| {
                        n.kind == "statement"
                            && n.children.iter().any(|c| c.kind == "'synchronized'")
                    })
                    .filter(|n| tests_lock(n, &fields))
                    .map(|n| Hit::with(n.span, lock_of(n)))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}
