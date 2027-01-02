//! A `ThreadLocal` field that gives each thread an object of its own.
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// Whether the field `name` of the file is a `ThreadLocal` whose supplier creates a new object and
/// that nothing sets.
#[must_use]
pub fn per_thread(root: &SyntaxNode, name: &str) -> bool {
    let nodes = all_descendants(root);
    let set = format!("{name}.set(");
    let reset = nodes.iter().any(|node| node.kind == "expression" && text(node).contains(&set));
    !reset
        && nodes
            .iter()
            .filter(|node| node.kind == "fieldDeclaration")
            .flat_map(|field| all_descendants(field))
            .filter(|node| node.kind == "variableDeclarator")
            .filter(|node| node.children.first().is_some_and(|id| text(id) == name))
            .any(|declarator| declarator.children.last().is_some_and(supplies_new))
}

/// `ThreadLocal.withInitial(() -> new X())`, `ThreadLocal.withInitial(X::new)`, or an anonymous
/// class whose `initialValue` returns a new object.
fn supplies_new(initializer: &SyntaxNode) -> bool {
    let written = text(initializer);
    let nodes = all_descendants(initializer);
    if written.starts_with("newThreadLocal") || written.starts_with("newjava.lang.ThreadLocal") {
        return written.contains("initialValue()") && returns_new(&nodes);
    }
    if !written.contains("ThreadLocal.withInitial(") {
        return false;
    }
    if written.ends_with("::new)") {
        return true;
    }
    nodes
        .iter()
        .find(|node| node.kind == "lambdaBody")
        .is_some_and(|body| match body.children.first() {
            Some(expression) if expression.kind == "expression" => is_creation(expression),
            _ => returns_new(&all_descendants(body)),
        })
}

fn is_creation(expression: &SyntaxNode) -> bool {
    expression.children.first().is_some_and(|c| c.kind == "'new'")
}

/// Whether there is a return and every one returns a new object.
fn returns_new(nodes: &[&SyntaxNode]) -> bool {
    let returns: Vec<bool> = nodes
        .iter()
        .filter(|node| node.kind == "statement" && node.children.first().is_some_and(|c| c.kind == "'return'"))
        .map(|node| node.children.get(1).is_some_and(is_creation))
        .collect();
    !returns.is_empty() && returns.iter().all(|created| *created)
}
