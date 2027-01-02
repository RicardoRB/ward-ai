//! `putIfAbsent` whose value is read as if it had been stored.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_engine::domain::check::{text, visits};

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

fn used_after(later: &[&ward_analysis_api::domain::ir::SyntaxNode], variable: &str) -> bool {
    later
        .iter()
        .flat_map(|statement| all_descendants(statement))
        .any(|node| node.kind == "identifier" && text(node) == variable)
}

/// A `putIfAbsent` whose value is read afterwards as if it had been stored.
pub fn put_if_absent_ignored() -> FindBoxed {
    let put = regex("^[\\w.]+\\.putIfAbsent\\(.*,(\\w+)\\);$");
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "block") {
            let statements = kids(visit.node, "blockStatement");
            for (index, statement) in statements.iter().enumerate() {
                let Some(found) = put.captures(&text(statement)) else {
                    continue;
                };
                let variable = found.text(1);
                if used_after(&statements[index + 1..], variable) {
                    hits.push(Hit::with(statement.span, variable.to_owned()));
                }
            }
        }
        hits
    })
}
