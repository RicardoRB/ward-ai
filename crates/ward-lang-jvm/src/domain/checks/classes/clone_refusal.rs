//! A `clone()` that only throws, which makes no second instance.
use crate::domain::checks::jnodes::{members_of, name};
use ward_analysis_api::domain::ir::SyntaxNode;

/// Whether the class declares a `clone()` whose whole body is one `throw`.
#[must_use]
pub fn refuses_to_clone(class: &SyntaxNode) -> bool {
    members_of(class).iter().any(|member| {
        member.node.kind == "methodDeclaration"
            && name(member.node) == "clone"
            && member.node.child("formalParameters").is_some_and(|list| list.children.len() == 2)
            && only_throws(member.node)
    })
}

fn only_throws(method: &SyntaxNode) -> bool {
    let Some(block) = method.child("methodBody").and_then(|body| body.child("block")) else {
        return false;
    };
    let statements: Vec<&SyntaxNode> = block.children.iter().filter(|c| c.kind == "blockStatement").collect();
    match statements.as_slice() {
        [only] => only.child("statement").is_some_and(|s| s.children.first().is_some_and(|c| c.kind == "'throw'")),
        _ => false,
    }
}
