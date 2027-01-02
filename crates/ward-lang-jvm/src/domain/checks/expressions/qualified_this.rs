//! `Outer.this` inside `Outer`.
use crate::domain::tree_shapes::MEMBER_ACCESS_PARTS;
use crate::domain::checks::jnodes::name;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn qualifier(expression: &SyntaxNode) -> Option<String> {
    let parts = &expression.children;
    (parts.len() == MEMBER_ACCESS_PARTS && parts[2].kind == "'this'" && parts[0].kind == "expression")
        .then(|| text(&parts[0]))
}

fn enclosing(up: &[&SyntaxNode]) -> String {
    const KINDS: [&str; 4] = [
        "classDeclaration",
        "interfaceDeclaration",
        "enumDeclaration",
        "recordDeclaration",
    ];
    for ancestor in up.iter().rev() {
        if ancestor.kind == "classCreatorRest" {
            return String::new();
        }
        if KINDS.contains(&ancestor.kind.as_str()) {
            return name(ancestor);
        }
    }
    String::new()
}

/// `Outer.this` written inside `Outer` itself.
pub fn useless_qualified_this() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter_map(|visit| {
                let written = qualifier(visit.node).filter(|q| !q.is_empty())?;
                (written == enclosing(&visit.ancestors))
                    .then(|| Hit::with(visit.node.span, written))
            })
            .collect()
    })
}
