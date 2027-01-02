//! Stores in `return` statements that nothing reads.
use crate::domain::checks::jsyntax::{assignment_target, is_assignment};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// A `return` that assigns to a local variable or parameter of its method, not to a field.
pub fn dead_store_in_return() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "statement")
            .into_iter()
            .filter_map(|visit| {
                let [first, value, ..] = visit.node.children.as_slice() else {
                    return None;
                };
                let name = assigned_name(first, value)?;
                let owner = visit.ancestors.iter().rev().find(|a| {
                    matches!(
                        a.kind.as_str(),
                        "methodDeclaration" | "constructorDeclaration" | "lambdaExpression"
                    )
                })?;
                declares(owner, &name).then(|| Hit::at(visit.node.span))
            })
            .collect()
    })
}

fn assigned_name(first: &SyntaxNode, value: &SyntaxNode) -> Option<String> {
    if first.kind != "'return'" || !is_assignment(value) {
        return None;
    }
    let target = assignment_target(value);
    target
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
        .then_some(target)
}

fn declares(owner: &SyntaxNode, name: &str) -> bool {
    all_descendants(owner)
        .into_iter()
        .any(|n| n.kind == "variableDeclaratorId" && text(n) == name)
}
