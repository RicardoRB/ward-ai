//! `clone` declared to return `Object`, so that every caller has to cast.

use crate::domain::checks::jnodes::{kids, name};
use crate::domain::checks::jsyntax::modifier_texts;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// Reports a `clone()` that returns `Object`, unless it can only refuse for good: its body is one
/// `throw` and either the method or the class that holds it is final.
pub fn clone_return_type() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|kind| kind == "methodDeclaration")
            .into_iter()
            .filter(|visit| returns_object(visit.node) && !(only_throws(visit.node) && sealed(&visit.ancestors)))
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

fn returns_object(method: &SyntaxNode) -> bool {
    let written = method.child("typeTypeOrVoid").map(text);
    name(method) == "clone"
        && matches!(written.as_deref(), Some("Object" | "java.lang.Object"))
        && method.child("formalParameters").is_some_and(|list| !all_descendants(list).iter().any(|n| n.kind == "formalParameter"))
}

fn only_throws(method: &SyntaxNode) -> bool {
    let Some(block) = method.child("methodBody").and_then(|body| body.child("block")) else {
        return false;
    };
    match kids(block, "blockStatement").as_slice() {
        [only] => only.child("statement").is_some_and(|statement| statement.child("'throw'").is_some()),
        _ => false,
    }
}

/// Whether the method, or the class body that holds it, cannot be overridden.
fn sealed(ancestors: &[&SyntaxNode]) -> bool {
    let is_final = |node: &SyntaxNode| modifier_texts(node).iter().any(|word| word == "final");
    let wrapper = |node: &&&SyntaxNode| matches!(node.kind.as_str(), "classBodyDeclaration" | "typeDeclaration");
    if ancestors.iter().rev().find(wrapper).is_some_and(|method| is_final(method)) {
        return true;
    }
    let Some(body) = ancestors.iter().rposition(|a| a.kind == "classBody") else {
        return false;
    };
    ancestors[..body].last().is_some_and(|holder| holder.kind == "classDeclaration")
        && ancestors[..body].iter().rev().find(wrapper).is_some_and(|class| is_final(class))
}
