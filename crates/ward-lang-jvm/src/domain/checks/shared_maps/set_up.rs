//! A map that is filled only while its owner is being set up: every write holds one lock and comes
//! after a check that refuses it in another state of the object, so the reads that hold no lock
//! run once nothing writes.
use super::super::jnodes::{kid, name};
use super::super::support::{all_descendants, descendants};
use super::{Access, Subject, locks};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

pub(super) fn only(accesses: &[&Access<'_>], subject: &Subject<'_>) -> bool {
    let writes: Vec<&Access<'_>> = accesses.iter().copied().filter(|access| access.write).collect();
    locks::share_a_lock(&writes, subject) && writes.iter().all(|write| refused_late(write))
}

/// Whether a statement before the write, in a block around it, is an `if` that throws on a
/// condition of the object alone: one that names no parameter of the method.
fn refused_late(write: &Access<'_>) -> bool {
    let ancestors = &write.visit.ancestors;
    let parameters: Vec<String> = ancestors
        .iter()
        .filter(|a| a.kind == "methodDeclaration")
        .filter_map(|method| kid(method, "formalParameters"))
        .flat_map(|list| descendants(list, "variableDeclaratorId"))
        .map(name)
        .collect();
    ancestors.iter().enumerate().filter(|(_, a)| a.kind == "block").any(|(at, block)| {
        let inside = ancestors.get(at + 1).copied();
        block
            .children
            .iter()
            .take_while(|statement| !inside.is_some_and(|inside| std::ptr::eq(*statement, inside)))
            .any(|statement| refuses(statement, &parameters))
    })
}

fn refuses(statement: &SyntaxNode, parameters: &[String]) -> bool {
    let Some(statement) = kid(statement, "statement") else { return false };
    let is_if = statement.children.first().is_some_and(|c| c.kind == "'if'");
    let condition = statement.children.iter().find(|c| matches!(c.kind.as_str(), "expression" | "parExpression"));
    is_if
        && all_descendants(statement).into_iter().any(|n| n.kind == "'throw'")
        && condition.is_some_and(|condition| {
            !all_descendants(condition).into_iter().any(|n| n.kind == "identifier" && parameters.contains(&text(n)))
        })
}
