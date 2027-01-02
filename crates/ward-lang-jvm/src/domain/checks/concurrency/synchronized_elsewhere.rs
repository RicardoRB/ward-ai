//! A class that synchronizes on its own monitor beside one of its members.
use crate::domain::checks::jnodes::holder_modifiers;
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

/// Whether another member of the class of the member at `visit` takes the monitor of the object:
/// a `synchronized` instance method or a `synchronized (this)` block.
#[must_use]
pub fn synchronized_elsewhere(visit: &Visit<'_>) -> bool {
    let Some(body) = visit.ancestors.last() else {
        return false;
    };
    body.children
        .iter()
        .filter(|member| member.kind == "classBodyDeclaration" && member.span != visit.node.span && !serialization_hook(member))
        .any(|member| synchronized_method(member) || locks_this(member))
}

/// Whether the member is `writeObject` or `readObject`, which no other thread's state relies on.
fn serialization_hook(member: &SyntaxNode) -> bool {
    all_descendants(member)
        .into_iter()
        .find(|node| node.kind == "methodDeclaration")
        .is_some_and(|method| method.children.iter().any(|c| c.kind == "identifier" && matches!(text(c).as_str(), "writeObject" | "readObject")))
}

fn synchronized_method(member: &SyntaxNode) -> bool {
    let words = holder_modifiers(member);
    words.iter().any(|w| w == "synchronized") && !words.iter().any(|w| w == "static")
}

/// A `synchronized (this)` in the member's own code; a nested class has another `this`.
fn locks_this(member: &SyntaxNode) -> bool {
    let nested: Vec<&SyntaxNode> = all_descendants(member).into_iter().filter(|n| n.kind == "classBody").collect();
    all_descendants(member).into_iter().any(|node| {
        let locks = matches!(node.children.as_slice(), [keyword, _, lock, ..] if node.kind == "statement" && keyword.kind == "'synchronized'" && text(lock) == "this");
        locks && !nested.iter().any(|body| all_descendants(body).iter().any(|inner| inner.span == node.span))
    })
}
