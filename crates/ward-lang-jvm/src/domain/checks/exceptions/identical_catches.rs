//! Catch branches with the same body.
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const STATEMENT: &str = "statement";

fn broad(clause: &SyntaxNode) -> bool {
    const BROAD: [&str; 7] = [
        "Throwable",
        "Exception",
        "RuntimeException",
        "Error",
        "IOException",
        "ReflectiveOperationException",
        "SQLException",
    ];
    kid(clause, "catchType").is_some_and(|ty| {
        kids(ty, "qualifiedName")
            .into_iter()
            .any(|n| BROAD.contains(&text(n).rsplit('.').next().unwrap_or("")))
    })
}

fn catch_body(clause: &SyntaxNode) -> String {
    kid(clause, "block").map(text).unwrap_or_default()
}

/// A `catch` branch with the same body as an earlier branch of the same `try`.
pub fn identical_catch_branches() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == STATEMENT) {
            let clauses = kids(visit.node, "catchClause");
            for (index, clause) in clauses.iter().enumerate().skip(1) {
                if broad(clause) {
                    continue;
                }
                let body = catch_body(clause);
                let earlier = clauses[..index]
                    .iter()
                    .find(|e| !broad(e) && catch_body(e) == body);
                if let Some(earlier) = earlier {
                    hits.push(Hit::with(
                        clause.span,
                        kid(earlier, "catchType").map(text).unwrap_or_default(),
                    ));
                }
            }
        }
        hits
    })
}
