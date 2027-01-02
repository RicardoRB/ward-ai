//! A resource of a `try` header that only gives a variable another name.

use crate::domain::checks::bindings::{Binding, local_reassigned, plain_name, resolve};
use crate::domain::checks::jnodes::{holder_modifiers, kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

/// `try (T copy = name)`, unless `try (name)` would not compile: the variable is reassigned, or it
/// is a field that is not final.
pub fn copied_resource() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "resource")
            .into_iter()
            .filter(|v| {
                let copied = kid(v.node, "variableDeclaratorId").and_then(|_| kid(v.node, "expression"));
                let name = copied.filter(|e| is_identifier(e)).and_then(plain_name);
                name.is_some_and(|name| could_be_named(v, &name))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn is_identifier(expression: &SyntaxNode) -> bool {
    kid(expression, "primary").is_some_and(|p| kid(p, "identifier").is_some())
}

fn could_be_named(visit: &Visit, name: &str) -> bool {
    match resolve(visit, name) {
        Some(Binding::Local { scope, .. }) => !local_reassigned(scope, name),
        Some(Binding::Parameter) => visit
            .ancestors
            .iter()
            .rev()
            .find(|a| matches!(a.kind.as_str(), "methodDeclaration" | "constructorDeclaration"))
            .is_none_or(|scope| !local_reassigned(scope, name)),
        Some(Binding::Field) => !visit.ancestors.iter().any(|a| declares_open_field(a, name)),
        None => true,
    }
}

fn declares_open_field(class: &SyntaxNode, name: &str) -> bool {
    class.kind == "classBody"
        && kids(class, "classBodyDeclaration").into_iter().any(|member| {
            let declared = kid(member, "memberDeclaration")
                .and_then(|m| kid(m, "fieldDeclaration"))
                .and_then(|f| kid(f, "variableDeclarators"));
            declared.is_some_and(|list| {
                kids(list, "variableDeclarator")
                    .into_iter()
                    .any(|one| kid(one, "variableDeclaratorId").is_some_and(|id| text(id) == name))
            }) && !holder_modifiers(member).iter().any(|m| m == "final")
        })
}
