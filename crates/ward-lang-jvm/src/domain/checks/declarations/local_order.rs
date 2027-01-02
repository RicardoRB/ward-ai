//! Where locals are declared in a block.
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn calls_constructor(statement: &SyntaxNode) -> bool {
    let written = text(statement);
    written.starts_with("super(") || written.starts_with("this(")
}

/// A local declared with a type before another kind of statement, or declared with an initializer.
pub fn local_declaration_order() -> FindBoxed {
    Box::new(|root, _| {
        let mut found = Vec::new();
        for visit in visits(root, &|k| k == "block") {
            let statements = kids(visit.node, "blockStatement");
            // Before Java 25 nothing may stand before `super(...)` or `this(...)`, so the
            // declarations start after it.
            let first_other = statements
                .iter()
                .enumerate()
                .position(|(at, s)| kid(s, "localVariableDeclaration").is_none() && !(at == 0 && calls_constructor(s)));
            for (index, statement) in statements.iter().enumerate() {
                let Some(declaration) = kid(statement, "localVariableDeclaration") else {
                    continue;
                };
                let other_seen = first_other.is_some_and(|other| other < index);
                let initialized = all_descendants(declaration).iter().any(|n| n.kind == "'='");
                if kid(declaration, "'var'").is_none() && (other_seen || initialized) {
                    found.push(Hit::at(declaration.span));
                }
            }
        }
        found
    })
}
